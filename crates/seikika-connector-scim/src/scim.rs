//! The part of SCIM 2.0 this connector speaks (RFC 7643 and RFC 7644), and where the big
//! providers write it their own way: what a user and a group hold, PATCH, and lookups.
//!
//! Attributes that the portal has no use for are ignored, not refused. Providers send dozens by
//! default, and refusing one would also refuse the change beside it, such as `active: false`.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(crate) const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
pub(crate) const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
pub(crate) const ENTERPRISE: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
/// What only this portal knows of a group: its slug, parent and GitHub team.
pub(crate) const SEIKIKA: &str = "urn:ietf:params:scim:schemas:extension:seikika:2.0:Group";
/// Longer text is no name, and a provider could fill the portal's database with it.
const MAX_TEXT: usize = 1024;

/// Why a request is refused: `scimType` (RFC 7644 §3.12) and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refusal(pub(crate) &'static str, pub(crate) String);

fn refuse<T>(kind: &'static str, why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal(kind, why.into()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Kind {
    User,
    Group,
}

impl Kind {
    /// The kind behind an endpoint such as `/Users`.
    pub(crate) fn of(endpoint: &str) -> Option<Kind> {
        [Kind::User, Kind::Group]
            .into_iter()
            .find(|k| k.endpoint() == endpoint)
    }

    pub(crate) fn endpoint(self) -> &'static str {
        match self {
            Kind::User => "Users",
            Kind::Group => "Groups",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::User => "User",
            Kind::Group => "Group",
        }
    }

    pub(crate) fn schema(self) -> &'static str {
        match self {
            Kind::User => USER,
            Kind::Group => GROUP,
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Kind::User => ENTERPRISE,
            Kind::Group => SEIKIKA,
        }
    }

    /// The attribute that names the resource. It is always there, and no two resources share it.
    fn naming(self) -> &'static str {
        match self {
            Kind::User => "userName",
            Kind::Group => "displayName",
        }
    }

    /// The attributes of the core schema, or of the extension.
    pub(crate) fn attributes(self, extension: bool) -> &'static [Attribute] {
        match (self, extension) {
            (Kind::User, false) => USER_ATTRIBUTES,
            (Kind::User, true) => ENTERPRISE_ATTRIBUTES,
            (Kind::Group, false) => GROUP_ATTRIBUTES,
            (Kind::Group, true) => SEIKIKA_ATTRIBUTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Text,
    Flag,
    Complex(&'static [(&'static str, Shape)]),
    Many(&'static [(&'static str, Shape)]),
    /// The members of a group. They are kept as a set of ids, beside the other attributes.
    Members,
}

pub(crate) type Attribute = (&'static str, Shape);

const USER_ATTRIBUTES: &[Attribute] = &[
    ("userName", Shape::Text),
    ("externalId", Shape::Text),
    ("displayName", Shape::Text),
    (
        "name",
        Shape::Complex(&[
            ("formatted", Shape::Text),
            ("givenName", Shape::Text),
            ("familyName", Shape::Text),
        ]),
    ),
    ("title", Shape::Text),
    ("active", Shape::Flag),
    (
        "emails",
        Shape::Many(&[
            ("value", Shape::Text),
            ("type", Shape::Text),
            ("primary", Shape::Flag),
        ]),
    ),
];
const ENTERPRISE_ATTRIBUTES: &[Attribute] = &[("department", Shape::Text)];
const GROUP_ATTRIBUTES: &[Attribute] = &[
    ("displayName", Shape::Text),
    ("externalId", Shape::Text),
    ("members", Shape::Members),
];
const SEIKIKA_ATTRIBUTES: &[Attribute] = &[
    ("slug", Shape::Text),
    ("parent", Shape::Text),
    ("githubTeam", Shape::Text),
];

/// What the provider said about one resource.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Resource {
    /// Every attribute but the members, under the names the schema gives them.
    pub(crate) attributes: Map<String, Value>,
    /// The ids of a group's members: users, and groups that belong to it.
    pub(crate) members: BTreeSet<String>,
}

impl Resource {
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        self.attributes.get(name)?.as_str()
    }

    pub(crate) fn extra(&self, kind: Kind, name: &str) -> Option<&str> {
        self.attributes.get(kind.extension())?.get(name)?.as_str()
    }

    /// Whether the person may be in the portal. A user is, until the provider says otherwise.
    pub(crate) fn active(&self) -> bool {
        self.attributes.get("active") != Some(&json!(false))
    }

    /// The resource that `body` describes in full. `before` is the one it replaces.
    pub(crate) fn replaced_by(
        kind: Kind,
        body: &Value,
        before: Option<&Resource>,
    ) -> Result<Resource, Refusal> {
        let mut new = Resource::default();
        let whole = json!({"op": "add", "value": body});
        new.operate(kind, &whole)?;
        // A replacement that does not mention `active` must not let someone back in.
        if let Some(before) = before.filter(|b| !b.active())
            && !new.attributes.contains_key("active")
        {
            let active = before.attributes["active"].clone();
            new.attributes.insert("active".into(), active);
        }
        new.complete(kind)?;
        Ok(new)
    }

    /// The resource after a PATCH, or why none of it applies.
    pub(crate) fn patched(&self, kind: Kind, body: &Value) -> Result<Resource, Refusal> {
        let operations = member(body, "Operations").and_then(Value::as_array);
        let Some(operations) = operations else {
            return refuse("invalidSyntax", "a PATCH needs a list of `Operations`");
        };
        let mut new = self.clone();
        for operation in operations {
            new.operate(kind, operation)?;
        }
        let name = kind.naming();
        if new.text(name).is_none() {
            return refuse("mutability", format!("`{name}` cannot be removed"));
        }
        new.complete(kind)?;
        Ok(new)
    }

    fn complete(&self, kind: Kind) -> Result<(), Refusal> {
        let name = kind.naming();
        let Some(value) = self.text(name).filter(|v| !v.trim().is_empty()) else {
            return refuse("invalidValue", format!("`{name}` is required"));
        };
        // Such a login would mean something else in a permission: everyone, or a whole group.
        let special = |c: char| c.is_whitespace() || c.is_control() || matches!(c, ':' | '#');
        if kind == Kind::User && (value == "*" || value.contains(special)) {
            let why = "`userName` cannot be `*` or hold a space, `:` or `#`";
            return refuse("invalidValue", why);
        }
        Ok(())
    }

    fn operate(&mut self, kind: Kind, operation: &Value) -> Result<(), Refusal> {
        let op = member(operation, "op").and_then(Value::as_str);
        let op = match op.unwrap_or_default().to_ascii_lowercase().as_str() {
            "add" => Op::Add,
            "replace" => Op::Replace,
            "remove" => Op::Remove,
            _ => return refuse("invalidSyntax", "`op` must be add, replace or remove"),
        };
        let value = member(operation, "value").unwrap_or(&Value::Null);
        match member(operation, "path") {
            Some(Value::String(path)) if !path.trim().is_empty() => {
                self.change(kind, op, path.trim(), value)
            }
            Some(Value::String(_) | Value::Null) | None if op != Op::Remove => {
                let Value::Object(values) = value else {
                    return refuse("invalidValue", "without `path`, `value` must be an object");
                };
                // Entra writes paths as the keys: `name.givenName`, or a whole URN.
                values
                    .iter()
                    .try_for_each(|(path, value)| self.change(kind, op, path, value))
            }
            Some(Value::String(_) | Value::Null) | None => {
                refuse("noTarget", "a remove needs a `path`")
            }
            Some(_) => refuse("invalidPath", "`path` must be text"),
        }
    }

    fn change(&mut self, kind: Kind, op: Op, path: &str, value: &Value) -> Result<(), Refusal> {
        let extension = kind.extension();
        if path.eq_ignore_ascii_case(extension) {
            // The whole extension: its attributes one by one.
            let Value::Object(values) = value else {
                self.attributes.remove(extension);
                return Ok(());
            };
            return values.iter().try_for_each(|(name, value)| {
                self.change(kind, op, &format!("{extension}:{name}"), value)
            });
        }
        let Some(path) = Path::parse(kind, path)? else {
            return Ok(());
        };
        if path.shape == Shape::Members {
            return change_members(&mut self.members, op, &path, value);
        }
        let holder = match path.extension {
            Some(urn) => {
                let all = self.attributes.entry(urn);
                all.or_insert_with(|| json!({})).as_object_mut()
            }
            None => Some(&mut self.attributes),
        };
        let Some(holder) = holder else {
            return Ok(());
        };
        change_attribute(holder, op, &path, value)?;
        if self.attributes.get(extension) == Some(&json!({})) {
            self.attributes.remove(extension);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Replace,
    Remove,
}

/// A member of a JSON object by name, which SCIM reads in any case.
fn member<'a>(of: &'a Value, name: &str) -> Option<&'a Value> {
    let mut all = of.as_object()?.iter();
    all.find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

/// Where a PATCH operation or a filter points: `attribute[filter].part`.
#[derive(Debug, Clone, PartialEq)]
struct Path {
    /// The extension that holds the attribute, unless the core schema does.
    extension: Option<&'static str>,
    name: &'static str,
    shape: Shape,
    filter: Option<Filter>,
    part: Option<Attribute>,
}

impl Path {
    /// `None` for an attribute this portal does not keep.
    fn parse(kind: Kind, text: &str) -> Result<Option<Path>, Refusal> {
        let core = kind.schema();
        let within = |urn: &str| {
            let head = text.get(..urn.len())?;
            let rest = text.get(urn.len()..)?.strip_prefix(':')?;
            head.eq_ignore_ascii_case(urn).then_some(rest)
        };
        let (extension, rest) = match (within(kind.extension()), within(core)) {
            (Some(rest), _) => (true, rest),
            (_, Some(rest)) => (false, rest),
            _ if text.to_ascii_lowercase().starts_with("urn:") => return Ok(None),
            _ => (false, text),
        };
        let end = rest.find(['.', '[']).unwrap_or(rest.len());
        let (name, rest) = rest.split_at(end);
        let known = kind.attributes(extension).iter();
        let Some(&(name, shape)) = known.clone().find(|(n, _)| n.eq_ignore_ascii_case(name)) else {
            let plain = |c: char| c.is_ascii_alphanumeric() || "-_$".contains(c);
            return if !name.is_empty() && name.chars().all(plain) {
                Ok(None)
            } else {
                refuse("invalidPath", format!("cannot read the path `{text}`"))
            };
        };
        let parts = match shape {
            Shape::Complex(parts) | Shape::Many(parts) => parts,
            Shape::Members => &[("value", Shape::Text)],
            _ => &[],
        };
        let bad = || Refusal("invalidPath", format!("cannot read the path `{text}`"));
        let (filter, rest) = match rest.strip_prefix('[') {
            Some(_) if !matches!(shape, Shape::Many(_) | Shape::Members) => return Err(bad()),
            Some(inner) => {
                let (inner, rest) = inner.rsplit_once(']').ok_or_else(bad)?;
                (Some(Filter::of_element(parts, inner)?), rest)
            }
            None => (None, rest),
        };
        let part = match rest.strip_prefix('.') {
            None if rest.is_empty() => None,
            None => return Err(bad()),
            Some(part) => match parts.iter().find(|(n, _)| n.eq_ignore_ascii_case(part)) {
                Some(part) => Some(*part),
                // `$ref` and `display` say nothing the portal keeps.
                None => return Ok(None),
            },
        };
        Ok(Some(Path {
            extension: extension.then(|| kind.extension()),
            name,
            shape,
            filter,
            part,
        }))
    }
}

fn wrong<T>(name: &str, what: &str) -> Result<T, Refusal> {
    refuse("invalidValue", format!("`{name}` must be {what}"))
}

/// The value as the schema wants it, or `None` for one that is empty: that unassigns it.
fn read(shape: Shape, name: &str, value: &Value) -> Result<Option<Value>, Refusal> {
    if value.is_null() {
        return Ok(None);
    }
    match shape {
        Shape::Text => read_text(name, value),
        Shape::Flag => read_flag(name, value).map(Some),
        Shape::Complex(parts) => {
            let out = read_parts(parts, name, value)?;
            Ok((!out.is_empty()).then_some(Value::Object(out)))
        }
        Shape::Many(parts) => {
            let mut all = Vec::new();
            for element in elements(value) {
                let element = match element {
                    Value::String(_) => json!({"value": element}),
                    other => other.clone(),
                };
                let element = read_parts(parts, name, &element)?;
                if element.contains_key("value") {
                    all.push(Value::Object(element));
                }
            }
            Ok((!all.is_empty()).then_some(Value::Array(all)))
        }
        Shape::Members => wrong(name, "a list of members"),
    }
}

fn read_text(name: &str, value: &Value) -> Result<Option<Value>, Refusal> {
    match value {
        Value::String(text) if text.is_empty() => Ok(None),
        Value::String(text) if text.len() > MAX_TEXT => {
            wrong(name, &format!("at most {MAX_TEXT} bytes long"))
        }
        Value::String(text) => Ok(Some(json!(text))),
        _ => wrong(name, "text"),
    }
}

/// Entra sends `"False"` unless its tenant URL has the compatibility flag.
fn read_flag(name: &str, value: &Value) -> Result<Value, Refusal> {
    let word = value.as_str().unwrap_or_default().to_ascii_lowercase();
    match (value, word.as_str()) {
        (Value::Bool(_), _) => Ok(value.clone()),
        (_, "true") => Ok(json!(true)),
        (_, "false") => Ok(json!(false)),
        _ => wrong(name, "true or false"),
    }
}

/// The parts of a complex value that the schema knows.
fn read_parts(
    parts: &'static [Attribute],
    name: &str,
    value: &Value,
) -> Result<Map<String, Value>, Refusal> {
    let Value::Object(given) = value else {
        return wrong(name, "an object");
    };
    let mut out = Map::new();
    for (key, value) in given {
        let part = parts.iter().find(|(n, _)| n.eq_ignore_ascii_case(key));
        if let Some((part, shape)) = part
            && let Some(value) = read(*shape, part, value)?
        {
            out.insert((*part).to_owned(), value);
        }
    }
    Ok(out)
}

/// A list, or the one element a provider sent in its place.
fn elements(value: &Value) -> &[Value] {
    match value {
        Value::Array(all) => all,
        Value::Null => &[],
        one => std::slice::from_ref(one),
    }
}

/// Sets one part of a complex attribute, or takes it away.
fn change_part(holder: &mut Map<String, Value>, name: &str, part: &str, new: Option<Value>) {
    let whole = holder.entry(name).or_insert_with(|| json!({}));
    if let Some(whole) = whole.as_object_mut() {
        match new {
            Some(new) => drop(whole.insert(part.to_owned(), new)),
            None => drop(whole.remove(part)),
        }
    }
    if holder.get(name) == Some(&json!({})) {
        holder.remove(name);
    }
}

fn change_attribute(
    holder: &mut Map<String, Value>,
    op: Op,
    path: &Path,
    value: &Value,
) -> Result<(), Refusal> {
    let name = path.name;
    // Without this, a slip in a provider's mapping would let someone back in.
    if name == "active" && (op == Op::Remove || value.is_null()) {
        return refuse("mutability", "`active` must be true or false");
    }
    if matches!(path.shape, Shape::Many(_)) && (path.filter.is_some() || path.part.is_some()) {
        return change_elements(holder, op, path, value);
    }
    let (shape, part) = match path.part {
        Some((part, shape)) => (shape, Some(part)),
        None => (path.shape, None),
    };
    let new = match op {
        Op::Remove => None,
        _ => read(shape, part.unwrap_or(name), value)?,
    };
    if let Some(part) = part {
        change_part(holder, name, part, new);
        return Ok(());
    }
    match (new, path.shape, op, holder.get_mut(name)) {
        (None, _, Op::Add, _) => {}
        (None, ..) => drop(holder.remove(name)),
        // The parts of a complex attribute that are not mentioned stay.
        (Some(Value::Object(new)), Shape::Complex(_), _, Some(Value::Object(old))) => {
            old.extend(new);
        }
        (Some(Value::Array(new)), Shape::Many(_), Op::Add, Some(Value::Array(old))) => {
            for element in new {
                old.retain(|o| o["value"] != element["value"]);
                put_element(old, element);
            }
        }
        (Some(new), ..) => drop(holder.insert(name.to_owned(), new)),
    }
    Ok(())
}

/// Adds an element. Only one can be the primary one.
fn put_element(all: &mut Vec<Value>, element: Value) {
    if element["primary"] == json!(true) {
        for other in all.iter_mut().filter_map(Value::as_object_mut) {
            other.remove("primary");
        }
    }
    all.push(element);
}

/// `emails[type eq "work"].value` and its like.
fn change_elements(
    holder: &mut Map<String, Value>,
    op: Op,
    path: &Path,
    value: &Value,
) -> Result<(), Refusal> {
    let held = holder.remove(path.name);
    let mut all = match held {
        Some(Value::Array(all)) => all,
        _ => Vec::new(),
    };
    let hit = |e: &Value| path.filter.as_ref().is_none_or(|f| f.matches(e));
    let result = (|| {
        let new = match (op, path.part) {
            (Op::Remove, _) => None,
            (_, Some((part, shape))) => read(shape, part, value)?.map(|v| json!({part: v})),
            (_, None) => read(path.shape, path.name, value)?.map(|v| v[0].clone()),
        };
        let Some(Value::Object(new)) = new else {
            match path.part.filter(|(part, _)| *part != "value") {
                Some((part, _)) => {
                    let hits = all.iter_mut().filter(|e| hit(e));
                    for element in hits.filter_map(Value::as_object_mut) {
                        element.remove(part);
                    }
                }
                // An address without its value is no address.
                None => all.retain(|e| !hit(e)),
            }
            return Ok(());
        };
        let mut found = false;
        for element in all.iter_mut().filter(|e| hit(e)) {
            found = true;
            if let Some(element) = element.as_object_mut() {
                element.extend(new.clone());
            }
        }
        if !found && new.contains_key("value") {
            // Entra writes a work address this way also when there is none yet.
            let mut element = path.filter.as_ref().map_or_else(Map::new, Filter::implied);
            element.extend(new);
            put_element(&mut all, Value::Object(element));
        }
        Ok(())
    })();
    if !all.is_empty() {
        holder.insert(path.name.to_owned(), Value::Array(all));
    }
    result
}

/// The ids that a `members` value lists. One that cannot be read refuses the change: skipping it
/// could leave someone in a group they were removed from.
fn member_ids(value: &Value) -> Result<BTreeSet<String>, Refusal> {
    let id = |m: &Value| {
        let id = m.as_str().or_else(|| member(m, "value")?.as_str());
        match id.filter(|id| !id.is_empty() && id.len() <= MAX_TEXT) {
            Some(id) => Ok(id.to_owned()),
            None => refuse("invalidValue", "each member needs a `value`: its id"),
        }
    };
    elements(value).iter().map(id).collect()
}

fn change_members(
    members: &mut BTreeSet<String>,
    op: Op,
    path: &Path,
    value: &Value,
) -> Result<(), Refusal> {
    if let Some(filter) = &path.filter {
        if op != Op::Remove {
            let why = "add members to `members`, without a filter";
            return refuse("invalidPath", why);
        }
        if !filter.names_values() {
            // It would find nobody, and the provider would take them for removed.
            return refuse("invalidPath", "select members by `value`, their id");
        }
        members.retain(|id| !filter.matches(&json!({"value": id})));
        return Ok(());
    }
    let listed = member_ids(value)?;
    match op {
        Op::Add => members.extend(listed),
        Op::Replace => *members = listed,
        // By the RFC, this empties the group. Entra means the members it lists.
        Op::Remove if !value.is_null() => members.retain(|id| !listed.contains(id)),
        Op::Remove => members.clear(),
    }
    Ok(())
}

/// A filter of the kind providers use: comparisons with `eq`, joined with `and`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Filter(Vec<(Target, Value)>);

#[derive(Debug, Clone, PartialEq)]
enum Target {
    /// `id`, which every resource has.
    Id,
    Path(Box<Path>),
    /// A part of the element that a filter in brackets looks at.
    Part(&'static str),
    /// An attribute that is not kept: nothing matches it.
    Unknown,
}

impl Filter {
    /// The filter of a list request.
    pub(crate) fn parse(kind: Kind, text: &str) -> Result<Filter, Refusal> {
        Self::comparisons(text, |name| {
            if name.eq_ignore_ascii_case("id") {
                return Ok(Target::Id);
            }
            Ok(match Path::parse(kind, name) {
                Ok(Some(path)) => Target::Path(Box::new(path)),
                Ok(None) => Target::Unknown,
                Err(Refusal(_, why)) => return refuse("invalidFilter", why),
            })
        })
    }

    fn of_element(parts: &'static [Attribute], text: &str) -> Result<Filter, Refusal> {
        Self::comparisons(text, |name| {
            let part = parts.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
            Ok(part.map_or(Target::Unknown, |(part, _)| Target::Part(part)))
        })
    }

    fn comparisons(
        text: &str,
        target: impl Fn(&str) -> Result<Target, Refusal>,
    ) -> Result<Filter, Refusal> {
        let bad = || {
            let why = format!("cannot read the filter `{text}`: use `eq`, joined with `and`");
            Refusal("invalidFilter", why)
        };
        let mut all = Vec::new();
        let mut words = words(text).ok_or_else(bad)?.into_iter();
        loop {
            let (Some(name), Some(op), Some(value)) = (words.next(), words.next(), words.next())
            else {
                return Err(bad());
            };
            if !op.eq_ignore_ascii_case("eq") {
                return Err(bad());
            }
            // Entra's own example leaves the quotes out.
            let value = serde_json::from_str(&value).unwrap_or(Value::String(value));
            all.push((target(&name)?, value));
            match words.next() {
                None => return Ok(Filter(all)),
                Some(word) if word.eq_ignore_ascii_case("and") => {}
                Some(_) => return Err(bad()),
            }
        }
    }

    /// The one text this filter wants `name` to be, for a lookup without reading every resource.
    pub(crate) fn exactly(&self, name: &str) -> Option<&str> {
        self.0.iter().find_map(|(target, value)| match target {
            Target::Path(p) if p.name == name && p.part.is_none() && p.extension.is_none() => {
                value.as_str()
            }
            _ => None,
        })
    }

    /// Whether it compares only the `value` of an element, and only with text.
    fn names_values(&self) -> bool {
        let known = |(target, wanted): &(Target, Value)| {
            *target == Target::Part("value") && wanted.is_string()
        };
        self.0.iter().all(known)
    }

    fn matches(&self, element: &Value) -> bool {
        self.0.iter().all(|(target, wanted)| match target {
            Target::Part(part) => same(part, &element[*part], wanted),
            _ => false,
        })
    }

    pub(crate) fn finds(&self, id: &str, resource: &Resource) -> bool {
        self.0.iter().all(|(target, wanted)| match target {
            Target::Id => wanted == id,
            Target::Path(path) if path.shape == Shape::Members => {
                let within = |m: &String| {
                    path.filter
                        .as_ref()
                        .is_none_or(|f| f.matches(&json!({"value": m})))
                };
                wanted
                    .as_str()
                    .is_some_and(|w| resource.members.iter().any(|m| m == w && within(m)))
            }
            Target::Path(path) => {
                let all = &resource.attributes;
                let held = match path.extension {
                    Some(urn) => all.get(urn).and_then(|of| of.get(path.name)),
                    None => all.get(path.name),
                };
                let part = path.part.map_or("value", |(part, _)| part);
                match (held, path.shape) {
                    (None, _) => false,
                    (Some(held), Shape::Many(_)) => elements(held).iter().any(|e| {
                        path.filter.as_ref().is_none_or(|f| f.matches(e))
                            && same(part, &e[part], wanted)
                    }),
                    (Some(held), Shape::Complex(_)) => same(part, &held[part], wanted),
                    (Some(held), _) => same(path.name, held, wanted),
                }
            }
            Target::Part(_) | Target::Unknown => false,
        })
    }

    /// The element that this filter would find.
    fn implied(&self) -> Map<String, Value> {
        let parts = self.0.iter().filter_map(|(target, value)| match target {
            Target::Part(part) => Some(((*part).to_owned(), value.clone())),
            _ => None,
        });
        parts.collect()
    }
}

/// Whether two values are the same to SCIM: ids to the letter, other text in any case.
fn same(name: &str, held: &Value, wanted: &Value) -> bool {
    match (held, wanted) {
        (Value::String(a), Value::String(b)) if name != "externalId" => folded(a) == folded(b),
        (Value::Bool(a), Value::String(b)) => a.to_string().eq_ignore_ascii_case(b),
        _ => held == wanted,
    }
}

/// Text as SCIM compares it where case does not count.
pub(crate) fn folded(text: &str) -> String {
    text.to_lowercase()
}

/// The words of a filter. A quoted text is one word and keeps its quotes, and a path keeps the
/// filter in its brackets.
fn words(text: &str) -> Option<Vec<String>> {
    let mut all = vec![String::new()];
    let (mut quoted, mut escaped, mut depth) = (false, false, 0u32);
    for c in text.chars() {
        let word = all.last_mut()?;
        if c == ' ' && !quoted && depth == 0 {
            if !word.is_empty() {
                all.push(String::new());
            }
            continue;
        }
        word.push(c);
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '[' if !quoted => depth += 1,
            ']' if !quoted => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    if all.last().is_some_and(String::is_empty) {
        all.pop();
    }
    (!quoted && depth == 0).then_some(all)
}

/// The schemas as `GET /Schemas` lists them.
pub(crate) fn schemas() -> Vec<Value> {
    let of = |(kind, extension): (Kind, bool)| {
        let id = if extension {
            kind.extension()
        } else {
            kind.schema()
        };
        let describe = |(name, shape): &Attribute| {
            let mut attribute = described(name, *shape);
            if *name == kind.naming() {
                attribute["required"] = json!(true);
                attribute["uniqueness"] = json!("server");
            }
            attribute
        };
        json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Schema"],
            "id": id,
            "name": id.rsplit(':').next(),
            "description": format!("What the portal keeps of a {}", kind.name()),
            "attributes": kind.attributes(extension).iter().map(describe).collect::<Vec<_>>(),
            "meta": {"resourceType": "Schema", "location": format!("/scim/v2/Schemas/{id}")},
        })
    };
    let all = [
        (Kind::User, false),
        (Kind::User, true),
        (Kind::Group, false),
        (Kind::Group, true),
    ];
    all.map(of).to_vec()
}

fn described(name: &str, shape: Shape) -> Value {
    let member: &[Attribute] = &[("value", Shape::Text), ("type", Shape::Text)];
    let (r#type, many, parts) = match shape {
        Shape::Text => ("string", false, None),
        Shape::Flag => ("boolean", false, None),
        Shape::Complex(parts) => ("complex", false, Some(parts)),
        Shape::Many(parts) => ("complex", true, Some(parts)),
        Shape::Members => ("complex", true, Some(member)),
    };
    let mut out = json!({
        "name": name,
        "type": r#type,
        "multiValued": many,
        "description": name,
        "required": false,
        "mutability": "readWrite",
        "returned": "default",
        "uniqueness": "none",
    });
    if shape == Shape::Text {
        out["caseExact"] = json!(name == "externalId");
    }
    if let Some(parts) = parts {
        let mut parts: Vec<Value> = parts.iter().map(|(n, s)| described(n, *s)).collect();
        if shape == Shape::Members {
            // Which resource a member is does not change: another one is another member. What kind
            // it is, the server knows from its id.
            for (part, mutability) in parts.iter_mut().zip(["immutable", "readOnly"]) {
                part["mutability"] = json!(mutability);
                part["caseExact"] = json!(true);
            }
            parts[1]["canonicalValues"] = json!(["User", "Group"]);
            parts.push(json!({
                "name": "$ref",
                "type": "reference",
                "referenceTypes": ["User", "Group"],
                "multiValued": false,
                "description": "The address of the member",
                "required": false,
                "caseExact": true,
                "mutability": "readOnly",
                "returned": "default",
                "uniqueness": "none",
            }));
        }
        out["subAttributes"] = json!(parts);
    }
    out
}
