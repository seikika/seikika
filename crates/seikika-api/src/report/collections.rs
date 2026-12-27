//! Project named collections from the same reader-visible entities as their detail links.

use super::{Audience, reportable_field};
use crate::access::Guard;
use seikika_derive::Derived;
use seikika_model::{Manifest, extend, manifest::Kind};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CollectionView<'a> {
    pub name: &'a str,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub kinds: Vec<&'a str>,
    pub columns: &'a [String],
    pub members: Vec<&'a str>,
    pub card_facts: BTreeMap<&'a str, &'a [String]>,
}

pub(super) fn project<'a>(
    m: &'a Manifest,
    d: &'a Derived,
    audience: Option<&Audience<'_>>,
    only: Option<&str>,
) -> Vec<CollectionView<'a>> {
    let kinds: BTreeMap<_, _> = m.kinds.iter().map(|k| (k.name.as_str(), k)).collect();
    let children_kind = m.federation.as_ref().and_then(|f| f.portals.as_deref());
    let mut views = Vec::new();
    for definition in m
        .collections
        .iter()
        .filter(|c| only.is_none_or(|name| c.name == name))
    {
        let member_kinds = definition.member_kinds(m);
        let allowed: BTreeSet<_> = member_kinds.iter().copied().collect();
        let mut members = Vec::new();
        let mut card_facts = BTreeMap::new();
        for (id, entity) in &d.entities {
            if !allowed.contains(entity.kind.as_str())
                || audience.is_some_and(|a| !a.visibility(id).view)
            {
                continue;
            }
            let Some(kind) = kinds.get(entity.kind.as_str()) else {
                continue;
            };
            let field =
                |name: &str| visible_field(&entity.fields, kind, id, name, children_kind, audience);
            if let Some(test) = &definition.predicate
                && field(&test.field) != Some(&test.equals)
            {
                continue;
            }
            members.push(id.as_str());
            if let Some(spec) = definition.cards.get(&entity.kind)
                && let Some(tag) = field(&spec.discriminator).and_then(Value::as_str)
                && let Some(facts) = spec.variants.get(tag)
            {
                card_facts.insert(id.as_str(), facts.as_slice());
            }
        }
        views.push(CollectionView {
            name: &definition.name,
            title: definition.title.as_deref().unwrap_or(&definition.name),
            description: definition.description.as_deref(),
            kinds: member_kinds,
            columns: &definition.columns,
            members,
            card_facts,
        });
    }
    views
}

fn visible_field<'a>(
    fields: &'a Map<String, Value>,
    kind: &Kind,
    id: &str,
    name: &str,
    children_kind: Option<&str>,
    audience: Option<&Audience<'_>>,
) -> Option<&'a Value> {
    let root = name
        .split_once(extend::SEPARATOR)
        .map_or(name, |(root, _)| root);
    if !reportable_field(root, children_kind == Some(&kind.name)) {
        return None;
    }
    let guard = Guard::field(Some(kind.fields.get(name)?));
    if guard.restricted() && !audience.is_some_and(|a| !a.guest && a.reads(id, guard)) {
        return None;
    }
    extend::get(fields, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Visibility;
    use seikika_derive::Entity;
    use serde_json::json;

    #[test]
    fn snapshot_collections_follow_visible_subjects_and_visible_observations() {
        let m: Manifest = serde_json::from_value(json!({
            "apiVersion":"seikika.com/v1alpha1", "portal":{"name":"catalog","owner":"group:team","seikika":"0.10"},
            "kinds":[{"name":"Package","identityFrom":["native"],"sources":{"default":["native"]},
                "fields":{"type":{"type":"string"},"tier":{"type":"string","facet":"operator"},"version":{"type":"string"}}}],
            "kindExtensions":[{"kind":"Package","namespace":"build","fields":{"channel":{"type":"string","facet":"operator"},"release":{"type":"string"},"privateRef":{"type":"ref","to":"Package","facet":"operator"}}}],
            "collections":[{"name":"assets","kinds":["Package"],"cards":{"Package":{"discriminator":"type","variants":{"library":["version"]}}}},
                {"name":"gold","kinds":["Package"],"where":{"field":"tier","equals":"gold"}},
                {"name":"restricted","kinds":["Package"],"where":{"field":"build.channel","equals":"internal-only"}},
                {"name":"public","kinds":["Package"],"columns":["build.release"],"where":{"field":"build.release","equals":"v1"},
                 "cards":{"Package":{"discriminator":"build.channel","variants":{"internal-only":["build.release"]}}}}]
        })).unwrap();
        let mut d = Derived::default();
        for (id, shape) in [
            ("pkg:alpha", "library"),
            ("pkg:beta", "other"),
            ("pkg:hidden", "library"),
        ] {
            let mut build = json!({"channel": "internal-only", "release": "v1"});
            if id == "pkg:alpha" {
                build["privateRef"] = json!("pkg:beta");
            }
            d.entities.insert(
                id.into(),
                Entity {
                    kind: "Package".into(),
                    fields: json!({"type":shape,"version":"1.0","tier":"gold","build":build})
                        .as_object()
                        .unwrap()
                        .clone(),
                    records: Vec::new(),
                    provenance: BTreeMap::new(),
                    inbound: BTreeMap::new(),
                },
            );
        }
        let mut a = Audience {
            subject: Some("user:ann"),
            reader: Default::default(),
            guest: false,
            groups: BTreeSet::new(),
            entities: ["pkg:alpha", "pkg:beta"]
                .into_iter()
                .map(|id| {
                    (
                        id,
                        Visibility {
                            view: true,
                            details: true,
                        },
                    )
                })
                .collect(),
        };
        let result = |a: Option<&Audience<'_>>| crate::report::snapshot(&m, &d, &Map::new(), a);
        let snapshot = result(Some(&a));
        let report = &snapshot["collections"];
        assert_eq!(report[0]["members"], json!(["pkg:alpha", "pkg:beta"]));
        assert_eq!(report[0]["cardFacts"], json!({"pkg:alpha":["version"]}));
        assert_eq!(report[1]["members"], json!([]));
        assert_eq!(report[2]["members"], json!([]));
        assert_eq!(report[3]["members"], json!(["pkg:alpha", "pkg:beta"]));
        assert_eq!(report[3]["cardFacts"], json!({}));
        assert_eq!(
            snapshot["entities"]["pkg:alpha"]["fields"]["build"]["channel"]["redacted"],
            true
        );
        assert!(snapshot["entities"]["pkg:alpha"].get("relations").is_none());
        let offline = result(None);
        assert!(offline["entities"]["pkg:alpha"].get("relations").is_none());
        assert_eq!(offline["collections"][1]["members"], json!([]));
        assert_eq!(offline["collections"][2]["members"], json!([]));
        assert_eq!(
            offline["entities"]["pkg:alpha"]["fields"]["build"],
            json!({"release":"v1"})
        );
        a.guest = true;
        let public = result(Some(&a));
        assert_eq!(
            public["entities"]["pkg:alpha"]["fields"]["build"],
            json!({"release":"v1"})
        );
        assert_eq!(public["collections"][2]["members"], json!([]));
        a.guest = false;
        a.reader.admin = true;
        let admin = result(Some(&a));
        assert_eq!(
            admin["entities"]["pkg:alpha"]["relations"],
            json!({"in": [], "out": [{"relation":"build.privateRef","to":"pkg:beta"}]})
        );
        assert_eq!(
            admin["entities"]["pkg:beta"]["relations"],
            json!({"in": [{"relation":"build.privateRef","from":"pkg:alpha"}], "out": []})
        );
        assert_eq!(
            admin["collections"][1]["members"],
            json!(["pkg:alpha", "pkg:beta"])
        );
        assert_eq!(
            admin["collections"][2]["members"],
            json!(["pkg:alpha", "pkg:beta"])
        );
        assert_eq!(
            admin["collections"][3]["cardFacts"]["pkg:alpha"],
            json!(["build.release"])
        );
    }
}
