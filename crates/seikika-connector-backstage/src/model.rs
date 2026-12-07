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
use std::collections::BTreeMap;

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

fn login(r: &EntityRef, deployment: &str, logins: &Logins) -> String {
    logins
        .get(&r.canonical())
        .cloned()
        .unwrap_or_else(|| r.slug(deployment))
}

/// The record for one entity: the entity as Backstage serves it, plus `deployment`, `ref`, its
/// parts, `slug`, each relation's parsed `target` (Backstage 1.x served one; catalog-backend
/// 4.0.0 removed it), a `login` for a user and each relation to one, from `logins`, and `link`,
/// the entity's page in Backstage's UI when `ui` is set. `None` for an entity without a valid
/// kind and name.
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
        data.insert("login".into(), Value::from(own));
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
