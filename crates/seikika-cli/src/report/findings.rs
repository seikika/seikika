//! The stable keys of explicit finding-based ratchets. The baseline stores hashes so keys
//! can include explanatory text without putting its original contents in the results file.

use seikika_derive::Score;
use seikika_model::Manifest;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn policy(m: &Manifest) -> BTreeMap<&str, BTreeSet<&str>> {
    m.scorecards
        .iter()
        .filter_map(|card| {
            let rules: BTreeSet<_> = card
                .rules
                .iter()
                .filter(|rule| rule.finding_identity == Some(true))
                .map(|rule| rule.name.as_str())
                .collect();
            (!rules.is_empty()).then_some((card.name.as_str(), rules))
        })
        .collect()
}

pub(crate) fn key(item: &Value) -> Option<String> {
    let key = item.as_str().or_else(|| {
        item.get("text")?.as_str()?;
        item.get("key")?.as_str()
    })?;
    (!key.trim().is_empty()).then(|| {
        Sha256::digest(key.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    })
}

pub(super) fn record(
    card: &str,
    entity: &str,
    score: &Score,
    rules: &BTreeSet<&str>,
) -> Result<Map<String, Value>, String> {
    let mut result = Map::new();
    for (rule, outcome) in score.rules.iter().flatten() {
        if outcome != "fail" || !rules.contains(rule.as_str()) {
            continue;
        }
        let keys = score
            .evidence
            .get(rule)
            .and_then(Value::as_array)
            .filter(|items| !items.is_empty())
            .and_then(|items| items.iter().map(key).collect::<Option<Vec<_>>>());
        let mut keys = keys.ok_or_else(|| format!(
            "{card} · {entity} · {rule}: findingIdentity requires a nonempty evidence list of strings or objects with key and text"
        ))?;
        keys.sort_unstable();
        result.insert(rule.clone(), json!(keys));
    }
    Ok(result)
}

/// Count additional occurrences, using the old list as a multiset.
pub(super) fn added(before: &[Value], after: &[Value]) -> usize {
    let mut counts = BTreeMap::<&str, usize>::new();
    for key in before.iter().filter_map(Value::as_str) {
        *counts.entry(key).or_default() += 1;
    }
    after
        .iter()
        .filter_map(Value::as_str)
        .filter(|key| {
            let count = counts.entry(key).or_default();
            let is_new = *count == 0;
            *count = count.saturating_sub(1);
            is_new
        })
        .count()
}
