//! Whether a portal serves what its sources say, as this checkout's connectors read them here.

use super::{Found, get};
use crate::client::Target;
use seikika_model::manifest::Connector;
use seikika_model::{Manifest, reserved};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// How many differences a failure names.
const NAMED: usize = 5;

/// One entity: its kind and fields.
type Entity = (String, Map<String, Value>);

/// The entities that the connectors of this checkout give, by id.
pub(super) struct Declared(BTreeMap<String, Entity>);

impl Declared {
    /// Run the connectors of the portal in `path` once. A tool that only panels ask gives no
    /// entity a field, so it is left out, and its secret is not needed here.
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        let source = seikika_model::load::load(path).map_err(|e| e.to_string())?;
        let manifest = crate::portal::manifest_from(&source)?;
        let (_, _, derived) = crate::report::live(path, false, &only_shown(&manifest))?;
        let entities = derived.entities.into_iter();
        Ok(Self(
            entities.map(|(id, e)| (id, (e.kind, e.fields))).collect(),
        ))
    }

    pub(super) async fn check(&self, target: &Target) -> Found {
        let served = served(target).await?;
        compare(&self.0, &served)
    }
}

/// The connectors whose records are shown in panels, and mapped to no entity.
fn only_shown(manifest: &Manifest) -> Vec<String> {
    let mapped = |connector: &str, record: &str| {
        let mut rules = manifest.kinds.iter().flat_map(|kind| &kind.map);
        rules.any(|rule| {
            let (from, kind) = rule.from_parts();
            kind == record && (from == "*" || from == connector)
        })
    };
    let shown = |c: &&Connector| {
        c.records.iter().all(|record| {
            let mut panels = manifest.panels.iter();
            panels.any(|panel| panel.reads(&c.name, record)) && !mapped(&c.name, record)
        })
    };
    let connectors = manifest.connectors.iter().filter(shown);
    connectors.map(|c| c.name.clone()).collect()
}

/// Every entity that the caller may see, by id.
async fn served(target: &Target) -> Result<BTreeMap<String, Entity>, String> {
    let mut all = BTreeMap::new();
    let mut cursor = String::new();
    loop {
        let page = get(target, &format!("/v1/entities?limit=1000{cursor}")).await?;
        for item in page["items"].as_array().into_iter().flatten() {
            let text = |key: &str| item[key].as_str().unwrap_or_default().to_owned();
            let fields = item["fields"].as_object().cloned().unwrap_or_default();
            all.insert(text("id"), (text("kind"), fields));
        }
        let Some(next) = page["next_cursor"].as_str() else {
            return Ok(all);
        };
        let next: String = url::form_urlencoded::byte_serialize(next.as_bytes()).collect();
        cursor = format!("&cursor={next}");
    }
}

fn hidden(value: &Value) -> bool {
    value["redacted"] == true
}

/// What the portal says about itself, such as its connectors. No source has it, and the manifest
/// and the state of this server decide it.
fn is_own(kind: &str) -> bool {
    reserved::is_reserved(kind) && !reserved::BINDABLE.contains(&kind)
}

fn compare(declared: &BTreeMap<String, Entity>, served: &BTreeMap<String, Entity>) -> Found {
    let mut wrong = Vec::new();
    let (mut kinds, mut secret) = (BTreeMap::new(), BTreeMap::new());
    for (id, (kind, fields)) in declared.iter().filter(|(_, (kind, _))| !is_own(kind)) {
        let Some((_, there)) = served.get(id) else {
            wrong.push(format!("{id} is not served to this caller"));
            continue;
        };
        *kinds.entry(kind.as_str()).or_insert(0_usize) += 1;
        for (name, here) in fields {
            match there.get(name).unwrap_or(&Value::Null) {
                there if hidden(there) => {
                    *secret.entry(format!("{kind}.{name}")).or_insert(0_usize) += 1;
                }
                there if there != here => {
                    wrong.push(format!(
                        "{id} has {name} {there}, and its source says {here}"
                    ));
                }
                _ => {}
            }
        }
    }
    let served = served.iter().filter(|(_, (kind, _))| !is_own(kind));
    let unknown = served.filter(|(id, _)| !declared.contains_key(*id));
    wrong.extend(unknown.map(|(id, _)| format!("{id} is served, and no source has it")));
    if !wrong.is_empty() {
        let more = match wrong.len().saturating_sub(NAMED) {
            0 => String::new(),
            more => format!("; and {more} more"),
        };
        wrong.truncate(NAMED);
        return Err(format!("{}{more}", wrong.join("; ")));
    }
    if kinds.is_empty() {
        return Err("the sources hold no entities".into());
    }
    let counts = |of: BTreeMap<String, usize>| {
        let each = of.into_iter().map(|(name, n)| format!("{n} {name}"));
        each.collect::<Vec<_>>().join(", ")
    };
    let kinds = counts(kinds.into_iter().map(|(k, n)| (k.to_owned(), n)).collect());
    let secret = match secret.is_empty() {
        true => String::new(),
        false => format!(". Hidden from this caller: {}", counts(secret)),
    };
    Ok(format!(
        "serves the same entities, fields and members as the sources: {kinds}{secret}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(entities: &Value) -> BTreeMap<String, Entity> {
        let each = entities.as_object().unwrap().iter();
        each.map(|(id, fields)| {
            let kind = id.split(':').next().unwrap().to_owned();
            (id.clone(), (kind, fields.as_object().unwrap().clone()))
        })
        .collect()
    }

    #[test]
    fn a_portal_that_serves_its_sources_is_good_and_says_what_it_hid() {
        let sources = of(&json!({"team:a": {"members": ["ada"]}, "user:ada": {"email": "a@b"}}));
        let served =
            of(&json!({"team:a": {"members": ["ada"]}, "user:ada": {"email": {"redacted": true}}}));
        let said = compare(&sources, &served).unwrap();
        assert!(said.contains("1 team, 1 user"), "{said}");
        assert!(
            said.ends_with("Hidden from this caller: 1 user.email"),
            "{said}"
        );
        assert!(compare(&of(&json!({})), &of(&json!({}))).is_err());
    }

    #[test]
    fn a_missing_a_changed_and_a_surplus_entity_are_named() {
        let sources = of(&json!({"team:a": {"members": ["ada"]}, "team:b": {}}));
        let served = of(&json!({"team:a": {"members": []}, "team:c": {}}));
        let why = compare(&sources, &served).unwrap_err();
        for part in [
            r#"team:a has members [], and its source says ["ada"]"#,
            "team:b is not served to this caller",
            "team:c is served, and no source has it",
        ] {
            assert!(why.contains(part), "{part}: {why}");
        }
    }

    #[test]
    fn a_failure_names_a_few_differences_and_counts_the_rest() {
        let many = (0..9).map(|n| (format!("team:{n}"), json!({}))).collect();
        let why = compare(&of(&Value::Object(many)), &of(&json!({}))).unwrap_err();
        assert!(why.ends_with("; and 4 more"), "{why}");
    }
}
