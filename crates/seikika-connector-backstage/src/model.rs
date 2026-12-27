//! Backstage entity references and the records the connector builds from entities. Pure: no I/O.
//!
//! An entity reference is `[<kind>:][<namespace>/]<name>`, compared without case
//! (`@backstage/catalog-model` `parseEntityRef`). Records are keyed by
//! `<deployment>:<kind>:<namespace>/<name>`, lowercased, so a Component and an API of the same name
//! are two records, and two deployments never share one.
//!
//! Each entity and each relation target also carries a `slug`, `<deployment>/<name>` or
//! `<deployment>/<namespace>/<name>` outside the default namespace, lowercased: a name unique
//! across deployments that a map rule can build an entity id from without parsing a reference. A
//! user, and each relation to one, carries a `login`: the user's email, lowercased, or the slug
//! when the user has none, so the same person in two deployments has one login.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Each Backstage kind is a record kind of its own, `backstage-<kind>` lowercased, so a map rule
/// reads one kind and an entry's `records` choose what it reads.
pub const PREFIX: &str = "backstage-";

/// The record kind of a Backstage kind: `API` is `backstage-api`.
pub fn record_kind(kind: &str) -> String {
    format!("{PREFIX}{}", kind.to_lowercase())
}

/// The Backstage kind, lowercased, of a record kind; `None` for one without the prefix.
pub fn backstage_kind(record_kind: &str) -> Option<&str> {
    record_kind.strip_prefix(PREFIX).filter(|k| !k.is_empty())
}

/// The kinds offered when the config names none: Backstage's own, without `Location` (where the
/// entities came from, not what they are) or `Template`.
pub const DEFAULT_KINDS: [&str; 7] = [
    "Component",
    "API",
    "System",
    "Domain",
    "Resource",
    "Group",
    "User",
];

/// An entity reference with every part present, as Backstage writes `targetRef`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityRef {
    pub kind: String,
    pub namespace: String,
    pub name: String,
}

impl EntityRef {
    /// Parse a reference, filling a missing kind or namespace from the defaults. `None` for an
    /// empty part, a kind without a name, or more than one `:` before the name.
    pub fn parse(s: &str, default_kind: Option<&str>, default_namespace: &str) -> Option<Self> {
        let (kind, rest) = match s.split_once(':') {
            Some((k, rest)) => (Some(k), rest),
            None => (None, s),
        };
        let (namespace, name) = match rest.split_once('/') {
            Some((ns, name)) => (ns, name),
            None => (default_namespace, rest),
        };
        let kind = kind.or(default_kind)?;
        if [kind, namespace, name]
            .iter()
            .any(|p| p.is_empty() || p.contains(':') || p.contains('/'))
        {
            return None;
        }
        Some(Self {
            kind: kind.to_owned(),
            namespace: namespace.to_owned(),
            name: name.to_owned(),
        })
    }

    /// The reference of an entity: its kind, `metadata.namespace` (default `default`) and name.
    pub fn of(entity: &Value) -> Option<Self> {
        let kind = entity["kind"].as_str()?;
        let name = entity["metadata"]["name"].as_str()?;
        let namespace = entity["metadata"]["namespace"]
            .as_str()
            .unwrap_or("default");
        Self::parse(&format!("{kind}:{namespace}/{name}"), None, "default")
    }

    /// `kind:namespace/name`, lowercased: the form Backstage compares.
    pub fn canonical(&self) -> String {
        format!("{}:{}/{}", self.kind, self.namespace, self.name).to_lowercase()
    }

    /// `<deployment>/[<namespace>/]<name>`, lowercased; the namespace is left out when it is
    /// `default`. Deployment labels have no `/`, so slugs of two deployments never meet.
    pub fn slug(&self, deployment: &str) -> String {
        if self.namespace.eq_ignore_ascii_case("default") {
            format!("{deployment}/{}", self.name)
        } else {
            format!("{deployment}/{}/{}", self.namespace, self.name)
        }
        .to_lowercase()
    }

    /// The record key: `<deployment>:<kind>:<namespace>/<name>`, lowercased, which a refresh
    /// parses back with [`EntityRef::from_external_id`].
    pub fn external_id(&self, deployment: &str) -> String {
        format!("{deployment}:{}", self.canonical())
    }

    /// Parse `<deployment>:<kind>:<namespace>/<name>`.
    pub fn from_external_id(id: &str) -> Option<(String, Self)> {
        let (deployment, rest) = id.split_once(':')?;
        if !valid_deployment(deployment) {
            return None;
        }
        let r = Self::parse(rest, None, "")?;
        Some((deployment.to_owned(), r))
    }
}

/// A deployment label: lowercase letters, digits and hyphens, starting with a letter or digit, as
/// a connector entry's name is.
pub fn valid_deployment(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A user entity's email, trimmed and lowercased, when it has one.
pub fn email(entity: &Value) -> Option<String> {
    let e = entity["spec"]["profile"]["email"].as_str()?.trim();
    (!e.is_empty()).then(|| e.to_lowercase())
}

/// Users' emails by canonical reference (`user:<namespace>/<name>`, lowercased), for logins.
pub type Logins = BTreeMap<String, String>;

/// The logins of the users among `entities`.
pub fn logins(entities: &[Value]) -> Logins {
    entities
        .iter()
        .filter(|e| {
            e["kind"]
                .as_str()
                .is_some_and(|k| k.eq_ignore_ascii_case("user"))
        })
        .filter_map(|e| Some((EntityRef::of(e)?.canonical(), email(e)?)))
        .collect()
}

/// People who share an email and so become one user, by their references: a placeholder address,
/// or one person's two accounts. `None` when every email is one person's. The email itself stays
/// out, because this goes to a log.
pub fn shared_logins(logins: &Logins) -> Option<String> {
    let mut by_email: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (r, email) in logins {
        by_email.entry(email).or_default().push(r);
    }
    let shared: Vec<String> = by_email
        .into_values()
        .filter(|refs| refs.len() > 1)
        .map(|refs| refs.join(", "))
        .collect();
    (!shared.is_empty()).then(|| {
        format!(
            "people with the same email become one user, who is in all of their groups: {}. Give \
             each person their own email if they are different people",
            shared.join("; ")
        )
    })
}

fn login(r: &EntityRef, deployment: &str, logins: &Logins) -> String {
    logins
        .get(&r.canonical())
        .cloned()
        .unwrap_or_else(|| r.slug(deployment))
}

/// `spec` keys that name other entities, as the relations do, and what a record holds elsewhere: an
/// API's `definition`.
const SPEC_ELSEWHERE: [&str; 15] = [
    "children",
    "consumesApis",
    "definition",
    "dependencyOf",
    "dependsOn",
    "domain",
    "memberOf",
    "members",
    "owner",
    "parent",
    "providesApis",
    "subcomponentOf",
    "subdomainOf",
    "system",
    "targets",
];

/// `metadata` keys that a record holds elsewhere, or that say nothing outside their own Backstage.
const METADATA_ELSEWHERE: [&str; 6] = [
    "annotations",
    "description",
    "etag",
    "namespace",
    "tags",
    "uid",
];

/// How the descriptor writes the references under each `spec` key, as the parts they have:
/// `name`, `kind:name`, `namespace/name` or `kind:namespace/name`, and the last for a list that
/// mixes them. It names no entity, because the portal decides who sees that one exists.
fn references(entity: &Value) -> Map<String, Value> {
    let form = |v: &Value| {
        let text = v.as_str().unwrap_or_default();
        match (text.contains(':'), text.contains('/')) {
            (false, false) => "name",
            (true, false) => "kind:name",
            (false, true) => "namespace/name",
            (true, true) => "kind:namespace/name",
        }
    };
    SPEC_ELSEWHERE
        .iter()
        .filter(|key| !matches!(**key, "definition" | "targets"))
        .filter_map(|key| {
            let form = match entity["spec"].get(*key)? {
                Value::Null => return None,
                Value::Array(list) => {
                    let mut forms = list.iter().map(form);
                    let first = forms.next().unwrap_or("name");
                    if forms.all(|f| f == first) {
                        first
                    } else {
                        "kind:namespace/name"
                    }
                }
                v => form(v),
            };
            Some(((*key).to_owned(), Value::from(form)))
        })
        .collect()
}

/// What a person's entry holds beside the name, email and groups. Annotations and labels stay out,
/// because they often hold directory ids.
fn person(entity: &Value) -> Value {
    let pick = |v: &Value, keys: &[&str]| -> Map<String, Value> {
        keys.iter()
            .filter_map(|k| Some(((*k).to_owned(), v.get(*k)?.clone())))
            .collect()
    };
    let profile = pick(&entity["spec"]["profile"], &["displayName", "picture"]);
    json!({
        "metadata": pick(&entity["metadata"], &["name", "title", "description", "links"]),
        "spec": {"profile": profile},
        "references": references(entity),
    })
}

/// What an entity holds that no mapped field does: `metadata` such as labels, links with their
/// icons and an organization's own keys, `spec` without references, and how it writes those.
fn extra(entity: &Value, group: bool) -> Value {
    let without = |v: &Value, keys: &[&str]| -> Map<String, Value> {
        v.as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| !keys.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };
    let mut metadata = without(&entity["metadata"], &METADATA_ELSEWHERE);
    if group && let Some(tags) = entity["metadata"].get("tags") {
        // The reserved Group kind has no field for tags.
        metadata.insert("tags".into(), tags.clone());
    }
    json!({
        "metadata": metadata,
        "spec": without(&entity["spec"], &SPEC_ELSEWHERE),
        "references": references(entity),
    })
}

/// The relations that only a relation holds, not a field with the target's id.
const API_RELATIONS: [&str; 2] = ["consumesApi", "providesApi"];

/// The APIs that `entity` provides or consumes, by canonical reference.
pub fn apis_of(entity: &Value) -> impl Iterator<Item = (&str, String)> {
    let relations = entity["relations"].as_array().into_iter().flatten();
    relations.filter_map(|rel| {
        let relation = rel["type"].as_str()?;
        let target = EntityRef::parse(rel["targetRef"].as_str()?, None, "default")?;
        (API_RELATIONS.contains(&relation) && target.kind.eq_ignore_ascii_case("api"))
            .then(|| (relation, target.canonical()))
    })
}

/// Name in `extra.missing` the APIs of a record that Backstage itself does not have (`absent`), by
/// relation. The portal has no entity to relate to or to hide, and without the name nobody could
/// see that the component uses such an API.
pub fn name_missing_apis(record: &mut Value, absent: &BTreeSet<String>) {
    let mut missing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (relation, api) in apis_of(record) {
        if absent.contains(&api) {
            missing.entry(relation.to_owned()).or_default().insert(api);
        }
    }
    if !missing.is_empty() {
        record["extra"]["missing"] = json!(missing);
    }
}

/// The record for one entity: the entity as Backstage serves it, plus `deployment`, `ref`, its
/// parts, `slug`, each relation's parsed `target` (Backstage 1.x served one; catalog-backend
/// 4.0.0 removed it), a `login` for a user and each relation to one, from `logins`, and `link`,
/// the entity's page in Backstage's UI when `ui` is set, and `extra`. A user also has `refs`, the
/// references of everyone with the same email. `None` for an entity without a valid kind and name.
pub fn record(
    deployment: &str,
    entity: &Value,
    ui: Option<&str>,
    logins: &Logins,
) -> Option<(String, Value)> {
    let r = EntityRef::of(entity)?;
    let mut data: Map<String, Value> = entity.as_object()?.clone();
    let relations: Vec<Value> = entity["relations"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .filter_map(|rel| {
                    let kind = rel["type"].as_str()?;
                    let target_ref = rel["targetRef"].as_str()?;
                    let t = EntityRef::parse(target_ref, None, "default")?;
                    let mut target = json!({
                        "kind": t.kind.to_lowercase(), "namespace": t.namespace.to_lowercase(),
                        "name": t.name.to_lowercase(), "slug": t.slug(deployment),
                    });
                    if t.kind.eq_ignore_ascii_case("user") {
                        target["login"] = Value::from(login(&t, deployment, logins));
                    }
                    Some(json!({"type": kind, "targetRef": t.canonical(), "target": target}))
                })
                .collect()
        })
        .unwrap_or_default();
    data.insert("relations".into(), Value::Array(relations));
    data.insert("deployment".into(), Value::from(deployment));
    data.insert("ref".into(), Value::from(r.canonical()));
    data.insert("namespace".into(), Value::from(r.namespace.as_str()));
    data.insert("name".into(), Value::from(r.name.as_str()));
    data.insert("slug".into(), Value::from(r.slug(deployment)));
    if r.kind.eq_ignore_ascii_case("user") {
        let own = email(entity).unwrap_or_else(|| r.slug(deployment));
        // Everyone with this email is one person, who answers to each of the references.
        let me = r.canonical();
        let mut refs = vec![me.clone()];
        refs.extend(
            logins
                .iter()
                .filter(|(other, login)| **login == own && **other != me)
                .map(|(other, _)| other.clone()),
        );
        data.insert("refs".into(), Value::from(refs));
        data.insert("login".into(), Value::from(own));
        data.insert("extra".into(), person(entity));
    } else {
        let group = r.kind.eq_ignore_ascii_case("group");
        data.insert("extra".into(), extra(entity, group));
    }
    data.entry("spec").or_insert_with(|| json!({}));
    if let Some(ui) = ui {
        data.insert(
            "link".into(),
            Value::from(format!(
                "{}/catalog/{}/{}/{}",
                ui.trim_end_matches('/'),
                r.namespace,
                r.kind.to_lowercase(),
                r.name
            )),
        );
    }
    Some((r.external_id(deployment), Value::Object(data)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refs_parse_as_backstage_parses_them() {
        let full = EntityRef::parse("component:acme/payments", None, "default").unwrap();
        assert_eq!(full.canonical(), "component:acme/payments");
        let short = EntityRef::parse("payments", Some("Group"), "default").unwrap();
        assert_eq!(short.canonical(), "group:default/payments");
        assert_eq!(
            EntityRef::parse("user:jun", None, "default")
                .unwrap()
                .canonical(),
            "user:default/jun"
        );
        assert!(EntityRef::parse("payments", None, "default").is_none());
        assert!(EntityRef::parse("a:b:c/d", None, "default").is_none());
        assert!(EntityRef::parse("component:/x", None, "default").is_none());
        assert!(EntityRef::parse("component:a/b/c", None, "default").is_none());
    }

    #[test]
    fn external_ids_round_trip_and_reject_a_bad_deployment() {
        let r = EntityRef::parse("API:Default/Identity", None, "default").unwrap();
        let id = r.external_id("acme");
        assert_eq!(id, "acme:api:default/identity");
        let (d, back) = EntityRef::from_external_id(&id).unwrap();
        assert_eq!((d.as_str(), back.canonical()), ("acme", r.canonical()));
        assert!(EntityRef::from_external_id("Acme:api:default/x").is_none());
        assert!(EntityRef::from_external_id("acme:default/x").is_none());
        assert!(EntityRef::from_external_id("acme").is_none());
    }

    #[test]
    fn a_record_carries_the_entity_its_ref_and_parsed_relations() {
        let entity = json!({
            "apiVersion": "backstage.io/v1alpha1", "kind": "Component",
            "metadata": {"name": "Payments", "uid": "u1",
                         "annotations": {"github.com/project-slug": "acme/payments"}},
            "spec": {"owner": "payments"},
            "relations": [{"type": "ownedBy", "targetRef": "group:default/payments"},
                          {"type": "broken", "targetRef": "not a ref"}],
        });
        let (id, data) = record(
            "acme",
            &entity,
            Some("https://backstage.acme.example/"),
            &Logins::new(),
        )
        .unwrap();
        assert_eq!(id, "acme:component:default/payments");
        assert_eq!(data["ref"], "component:default/payments");
        assert_eq!(data["namespace"], "default");
        assert_eq!(data["name"], "Payments");
        assert_eq!(data["deployment"], "acme");
        assert_eq!(
            data["metadata"]["annotations"]["github.com/project-slug"],
            "acme/payments"
        );
        assert_eq!(data["slug"], "acme/payments");
        assert_eq!(
            data["relations"],
            json!([{"type": "ownedBy", "targetRef": "group:default/payments",
                    "target": {"kind": "group", "namespace": "default", "name": "payments",
                               "slug": "acme/payments"}}])
        );
        assert_eq!(
            data["link"],
            "https://backstage.acme.example/catalog/default/component/Payments"
        );
    }

    #[test]
    fn extra_keeps_what_no_field_holds_and_names_no_other_entity() {
        let entity = json!({
            "kind": "API",
            "metadata": {"name": "Pay", "uid": "u", "etag": "e", "namespace": "shop",
                "description": "d", "tags": ["t"], "annotations": {"a/b": "c"},
                "labels": {"tier": "1"}, "links": [{"url": "https://x.example", "icon": "docs"}],
                "acme.example/map": {"icon": "box"}},
            "spec": {"type": "openapi", "owner": "secret", "system": "secret", "definition": "long",
                "dependsOn": ["resource:secret"], "environments": ["eu"]},
        });
        let none = Logins::new();
        let (_, data) = record("acme", &entity, None, &none).unwrap();
        assert_eq!(
            data["extra"],
            json!({
                "metadata": {"name": "Pay", "labels": {"tier": "1"},
                    "links": [{"url": "https://x.example", "icon": "docs"}],
                    "acme.example/map": {"icon": "box"}},
                "spec": {"type": "openapi", "environments": ["eu"]},
                "references": {"owner": "name", "system": "name", "dependsOn": "kind:name"},
            })
        );
        let group = json!({"kind": "Group", "metadata": {"name": "g", "tags": ["t"]}});
        let (_, data) = record("acme", &group, None, &none).unwrap();
        assert_eq!(data["extra"]["metadata"]["tags"], json!(["t"]));
        let user = json!({"kind": "User",
            "metadata": {"name": "Uma", "labels": {"x": "y"}, "annotations": {"ldap/dn": "z"}},
            "spec": {"profile": {"picture": "https://x.example/u", "email": "U@acme.example"},
                "memberOf": ["g", "group:shop/h"]}});
        let (_, data) = record("acme", &user, None, &none).unwrap();
        assert_eq!(
            data["extra"],
            json!({"metadata": {"name": "Uma"},
                "spec": {"profile": {"picture": "https://x.example/u"}},
                "references": {"memberOf": "kind:namespace/name"}})
        );
        assert_eq!(data["refs"], json!(["user:default/uma"]));
        let two = Logins::from([
            ("user:default/uma".to_owned(), "u@acme.example".to_owned()),
            ("user:shop/uma".to_owned(), "u@acme.example".to_owned()),
            ("user:default/bo".to_owned(), "bo@acme.example".to_owned()),
        ]);
        let (_, data) = record("acme", &user, None, &two).unwrap();
        assert_eq!(data["refs"], json!(["user:default/uma", "user:shop/uma"]));
    }

    #[test]
    fn an_entity_without_a_name_is_not_a_record() {
        let none = Logins::new();
        assert!(
            record(
                "acme",
                &json!({"kind": "Component", "metadata": {}}),
                None,
                &none
            )
            .is_none()
        );
        assert!(record("acme", &json!({"metadata": {"name": "x"}}), None, &none).is_none());
        let (_, data) = record(
            "acme",
            &json!({"kind": "Group", "metadata": {"name": "x"}}),
            None,
            &none,
        )
        .unwrap();
        assert_eq!(data["spec"], json!({}));
        assert_eq!(data["relations"], json!([]));
        assert!(data.get("link").is_none());
    }

    #[test]
    fn slugs_leave_out_the_default_namespace() {
        let r = EntityRef::parse("Component:Default/Payments", None, "default").unwrap();
        assert_eq!(r.slug("acme"), "acme/payments");
        let r = EntityRef::parse("component:Ops/Payments", None, "default").unwrap();
        assert_eq!(r.slug("acme"), "acme/ops/payments");
    }

    #[test]
    fn users_and_relations_to_them_share_a_login() {
        let users = [
            json!({"kind": "User", "metadata": {"name": "jun"},
                   "spec": {"profile": {"email": " Jun@Acme.example "}}}),
            json!({"kind": "User", "metadata": {"name": "ghost"}, "spec": {"profile": {"email": ""}}}),
        ];
        let logins = logins(&users);
        assert_eq!(
            logins,
            Logins::from([("user:default/jun".into(), "jun@acme.example".into())])
        );
        let (_, jun) = record("acme", &users[0], None, &logins).unwrap();
        assert_eq!(jun["login"], "jun@acme.example");
        let (_, ghost) = record("acme", &users[1], None, &logins).unwrap();
        assert_eq!(ghost["login"], "acme/ghost", "no email: the slug");
        let group = json!({"kind": "Group", "metadata": {"name": "payments"},
            "relations": [{"type": "hasMember", "targetRef": "user:default/jun"},
                          {"type": "hasMember", "targetRef": "user:default/ghost"},
                          {"type": "childOf", "targetRef": "group:default/eng"}]});
        let (_, g) = record("acme", &group, None, &logins).unwrap();
        assert_eq!(g["relations"][0]["target"]["login"], "jun@acme.example");
        assert_eq!(g["relations"][1]["target"]["login"], "acme/ghost");
        assert!(g["relations"][2]["target"].get("login").is_none());
    }

    #[test]
    fn people_who_share_an_email_are_named_without_it() {
        let mut logins = Logins::from([
            ("user:default/a".into(), "team@acme.example".into()),
            ("user:default/c".into(), "c@acme.example".into()),
        ]);
        assert_eq!(shared_logins(&logins), None);
        logins.insert("user:default/b".into(), "team@acme.example".into());
        let said = shared_logins(&logins).unwrap();
        assert!(said.contains("user:default/a, user:default/b."), "{said}");
        assert!(!said.contains('@') && !said.contains("default/c"), "{said}");
    }

    #[test]
    fn each_backstage_kind_is_a_record_kind() {
        assert_eq!(record_kind("API"), "backstage-api");
        assert_eq!(backstage_kind("backstage-api"), Some("api"));
        assert_eq!(backstage_kind("backstage-"), None);
        assert_eq!(backstage_kind("component"), None);
    }

    #[test]
    fn deployments_are_entry_names() {
        assert!(valid_deployment("acme"));
        assert!(valid_deployment("acme-eu-2"));
        assert!(!valid_deployment(""));
        assert!(!valid_deployment("-acme"));
        assert!(!valid_deployment("Acme"));
        assert!(!valid_deployment("acme_eu"));
    }
}
