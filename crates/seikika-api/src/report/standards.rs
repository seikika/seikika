//! The resolved standards a portal publishes, and its own audience-scoped source bindings.

use seikika_model::{Manifest, extend::SEPARATOR, manifest::Kind};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

pub(super) fn publish(m: &Manifest, children: &[Value], report: &mut Value) {
    let Some(federation) = &m.federation else {
        return;
    };
    let mut standards = Map::new();
    let mut links = Map::new();
    let visible = |key: &str| {
        children
            .iter()
            .any(|child| child["key"] == key && child["source"]["transport"].is_string())
    };
    for (id, standard) in &federation.standards {
        let cards: Map<_, _> = m
            .scorecards
            .iter()
            .filter(|card| standard.scorecards.contains(&card.name))
            .map(|card| (card.name.clone(), json!(card)))
            .collect();
        let kinds: Map<_, _> = m
            .kinds
            .iter()
            .filter(|kind| {
                standard.kinds.contains(&kind.name)
                    || m.scorecards
                        .iter()
                        .any(|card| cards.contains_key(&card.name) && card.targets_kind(kind))
            })
            .map(|kind| (kind.name.clone(), base_kind(m, kind)))
            .collect();
        // A federation may acquire facts differently. The digest covers the shared vocabulary
        // and resolved scoring policy, keeping acquisition and portal configuration out of it.
        let mut definitions = json!({"kinds": kinds, "scorecards": cards});
        let traits: Map<_, _> = m
            .traits
            .iter()
            .filter(|t| {
                m.scorecards.iter().any(|c| {
                    standard.scorecards.contains(&c.name)
                        && c.target_trait.as_ref() == Some(&t.name)
                })
            })
            .map(|t| (t.name.clone(), json!(t)))
            .collect();
        if !traits.is_empty() {
            definitions["traits"] = Value::Object(traits);
        }
        let digest = Sha256::digest(serde_json::to_vec(&definitions).expect("JSON definitions"));
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        standards.insert(id.clone(), json!({
            "title": standard.title, "version": standard.version,
            "role": standard.role,
            "scorecards": cards.keys().collect::<Vec<_>>(), "fingerprint": format!("sha256:{hex}"),
        }));
        let authority = standard.authority.as_deref().filter(|key| visible(key));
        let adopters: Vec<_> = standard
            .adopters
            .iter()
            .filter(|key| visible(key))
            .collect();
        if authority.is_some() || !adopters.is_empty() {
            links.insert(
                id.clone(),
                json!({"authority": authority, "adopters": adopters}),
            );
        }
    }
    if !standards.is_empty() {
        report["sharedStandards"] = standards.into();
    }
    if !links.is_empty() {
        report["standardLinks"] = links.into();
    }
}

fn base_kind(m: &Manifest, kind: &Kind) -> Value {
    let extensions: Vec<_> = m
        .kind_extensions
        .iter()
        .filter(|extension| extension.kind == kind.name)
        .collect();
    let fields: Map<_, _> = kind
        .fields
        .iter()
        .filter(|(name, _)| !name.contains(SEPARATOR))
        .map(|(name, field)| (name.clone(), json!(field)))
        .collect();
    let relations: Map<_, _> = kind
        .relations
        .iter()
        .filter(|(name, _)| {
            !extensions
                .iter()
                .any(|extension| extension.relations.contains_key(*name))
        })
        .map(|(name, relation)| (name.clone(), json!(relation)))
        .collect();
    json!({"fields": fields, "relations": relations})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_same_key_static_child_does_not_reveal_a_hidden_authority_link() {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "team", "owner": "group:team", "seikika": "0.8"},
            "federation": {
                "reportSources": {"federal": {"path": "federal.json", "title": "Federal"}},
                "standards": {"delivery": {"title": "Delivery", "version": "1", "role": "adopter",
                    "scorecards": ["readiness"], "authority": "federal"}}
            }
        }))
        .unwrap();
        let mut guest = json!({});
        publish(
            &manifest,
            &[json!({"key": "federal", "title": "Discovered child"})],
            &mut guest,
        );
        assert_eq!(guest["sharedStandards"]["delivery"]["version"], "1");
        assert!(guest.get("standardLinks").is_none());

        let mut member = json!({});
        publish(
            &manifest,
            &[json!({"key": "federal", "source": {"transport": "path"}})],
            &mut member,
        );
        assert_eq!(member["standardLinks"]["delivery"]["authority"], "federal");
    }
}
