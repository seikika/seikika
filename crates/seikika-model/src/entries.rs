//! Map rules over every connector entry of a record kind (D01M96RQE7Z3Y49AQTJZNDGBAZ7,
//! docs/design/backstage-compatibility.md §4.4).
//!
//! One connector is often declared several times: one entry per Backstage deployment, per
//! company, per region. Each entry keeps its own snapshot, freshness and precedence label, so a
//! deployment that is down goes stale on its own and an acquirer's claims can win. A package that
//! maps such records can't know the entries' names, so a rule may name every entry at once:
//!
//! ```yaml
//! kinds:
//!   - name: Component
//!     identityFrom: ['connector:*']
//!     sources: {default: ['connector:*']}
//!     map:
//!       - from: '*/backstage-entity'
//!         id: "'component:' + record.metadata.name"
//!         set: "{'title': record.metadata.title}"
//! ```
//!
//! Before anything else reads the manifest, each `*/<record kind>` rule becomes one rule per
//! connector entry whose `records` list that kind, in the order the connectors are declared, and
//! each `connector:*` in the kind's `identityFrom` and `sources` becomes those entries' labels in
//! the same order. So the operator sets precedence by the order they declare the entries, and
//! derive, validate and explain only ever see ordinary rules. A rule that matches no entry is
//! left as written, and validate reports it.

use serde_json::Value;

/// The wildcard that names every entry, in `from: '*/<record kind>'` and `connector:*`.
pub const ANY: &str = "*";
/// Every entry's own label, in `identityFrom`, `sources` and a wildcard rule's `source`.
pub const ANY_SOURCE: &str = "connector:*";

/// The key an expanded rule keeps its index in the authored `map` under, so diagnostics point at
/// the rule as written ([`crate::manifest::Manifest::map_rule_at`]). Never serialized.
pub const AT: &str = "$at";
/// The key marking every expansion of a wildcard rule after the first, whose expressions
/// validate has already checked. Never serialized.
pub const REPEAT: &str = "$repeat";

/// Expand wildcard map rules and sources in every kind and every kind extension. Runs before
/// `kindExtensions` are folded, so an extension's sources can name an entry before its wildcard,
/// as a kind's can, and a kind's `connector:*` means the entries its own rules match. In a kind
/// or extension with a wildcard rule, every rule keeps its authored index under [`AT`].
pub fn expand(doc: &mut Value) {
    let entries: Vec<(String, Vec<String>)> = doc
        .get("connectors")
        .and_then(Value::as_array)
        .map(|cs| {
            cs.iter()
                .filter_map(|c| {
                    let name = c.get("name")?.as_str()?.to_owned();
                    let records = c
                        .get("records")
                        .and_then(Value::as_array)
                        .map(|rs| {
                            rs.iter()
                                .filter_map(|r| r.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    Some((name, records))
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(exts) = doc.get_mut("kindExtensions").and_then(Value::as_array_mut) {
        for ext in exts {
            expand_kind(ext, &entries);
        }
    }
    if let Some(kinds) = doc.get_mut("kinds").and_then(Value::as_array_mut) {
        for kind in kinds {
            expand_kind(kind, &entries);
        }
    }
}

/// Expand one kind or kind extension.
fn expand_kind(kind: &mut Value, entries: &[(String, Vec<String>)]) {
    let Some(rules) = kind.get("map").and_then(Value::as_array) else {
        return;
    };
    if !rules.iter().any(|r| {
        r.get("from")
            .and_then(Value::as_str)
            .is_some_and(|f| f.starts_with("*/"))
    }) {
        return;
    }
    // The entries the kind's wildcard rules matched, in declaration order.
    let mut matched: Vec<&str> = Vec::new();
    let mut out = Vec::with_capacity(rules.len());
    for (at, rule) in rules.iter().enumerate() {
        let mut rule = rule.clone();
        if let Some(o) = rule.as_object_mut() {
            o.insert(AT.into(), Value::from(at));
        }
        let Some(record) = rule
            .get("from")
            .and_then(Value::as_str)
            .and_then(|f| f.strip_prefix("*/"))
        else {
            out.push(rule);
            continue;
        };
        let names: Vec<&str> = entries
            .iter()
            .filter(|(_, records)| records.iter().any(|r| r == record))
            .map(|(name, _)| name.as_str())
            .collect();
        if names.is_empty() {
            out.push(rule); // validate names the record kind no connector declares
            continue;
        }
        for (n, name) in names.into_iter().enumerate() {
            let mut one = rule.clone();
            if n > 0 {
                one[REPEAT] = Value::Bool(true);
            }
            one["from"] = Value::from(format!("{name}/{record}"));
            // `source: connector:*` is each entry's own label, which is the default.
            if one.get("source").and_then(Value::as_str) == Some(ANY_SOURCE) {
                one.as_object_mut().map(|o| o.remove("source"));
            }
            out.push(one);
            if !matched.contains(&name) {
                matched.push(name);
            }
        }
    }
    kind["map"] = Value::Array(out);
    if matched.is_empty() {
        return;
    }
    // `matched` follows rule order; precedence follows the order connectors are declared.
    let order: Vec<String> = entries
        .iter()
        .filter(|(name, _)| matched.contains(&name.as_str()))
        .map(|(name, _)| format!("connector:{name}"))
        .collect();
    if let Some(list) = kind.get_mut("identityFrom") {
        replace_any(list, &order);
    }
    if let Some(sources) = kind.get_mut("sources") {
        if let Some(list) = sources.get_mut("default") {
            replace_any(list, &order);
        }
        if let Some(fields) = sources.get_mut("fields").and_then(Value::as_object_mut) {
            for list in fields.values_mut() {
                replace_any(list, &order);
            }
        }
    }
}

/// Replace `connector:*` in a list of source labels with `order`, skipping labels the list
/// already names, so an explicit `[connector:acme, connector:*]` puts Acme first.
fn replace_any(list: &mut Value, order: &[String]) {
    let Some(items) = list.as_array() else {
        return;
    };
    if !items.iter().any(|s| s.as_str() == Some(ANY_SOURCE)) {
        return;
    }
    let named: Vec<&str> = items
        .iter()
        .filter_map(Value::as_str)
        .filter(|s| *s != ANY_SOURCE)
        .collect();
    let mut out = Vec::new();
    let mut expanded = false;
    for item in items {
        if item.as_str() == Some(ANY_SOURCE) {
            if std::mem::replace(&mut expanded, true) {
                continue; // a second `connector:*` adds nothing
            }
            out.extend(
                order
                    .iter()
                    .filter(|l| !named.contains(&l.as_str()))
                    .map(|l| Value::from(l.as_str())),
            );
        } else {
            out.push(item.clone());
        }
    }
    *list = Value::Array(out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc() -> Value {
        json!({
            "connectors": [
                {"name": "acme", "records": ["backstage-entity"]},
                {"name": "files", "records": ["file"]},
                {"name": "globex", "records": ["backstage-entity", "other"]},
            ],
            "kinds": [{
                "name": "Component",
                "identityFrom": ["connector:*"],
                "sources": {"default": ["native", "connector:*"],
                            "fields": {"owner": ["connector:globex", "connector:*"]}},
                "map": [
                    {"from": "*/backstage-entity", "id": "record.id", "set": "{}"},
                    {"from": "files/file", "id": "record.path", "set": "{}"},
                ],
            }],
        })
    }

    #[test]
    fn one_rule_per_entry_in_declaration_order() {
        let mut d = doc();
        expand(&mut d);
        let froms: Vec<&str> = d["kinds"][0]["map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["from"].as_str().unwrap())
            .collect();
        assert_eq!(
            froms,
            [
                "acme/backstage-entity",
                "globex/backstage-entity",
                "files/file"
            ]
        );
    }

    #[test]
    fn any_source_becomes_the_matched_entries_and_keeps_explicit_ones_first() {
        let mut d = doc();
        expand(&mut d);
        let k = &d["kinds"][0];
        assert_eq!(
            k["identityFrom"],
            json!(["connector:acme", "connector:globex"])
        );
        assert_eq!(
            k["sources"]["default"],
            json!(["native", "connector:acme", "connector:globex"])
        );
        // The entry named before the wildcard keeps its place, and is not repeated.
        assert_eq!(
            k["sources"]["fields"]["owner"],
            json!(["connector:globex", "connector:acme"])
        );
    }

    #[test]
    fn a_rule_that_matches_no_entry_is_left_for_validate() {
        let mut d = json!({"connectors": [{"name": "files", "records": ["file"]}],
            "kinds": [{"name": "K", "identityFrom": ["connector:*"],
                       "map": [{"from": "*/missing", "id": "x", "set": "{}"}]}]});
        expand(&mut d);
        assert_eq!(d["kinds"][0]["map"][0]["from"], "*/missing");
        assert_eq!(d["kinds"][0]["identityFrom"], json!(["connector:*"]));
    }

    #[test]
    fn each_rule_keeps_where_it_was_written() {
        let mut d = doc();
        expand(&mut d);
        let at: Vec<&Value> = d["kinds"][0]["map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r[AT])
            .collect();
        assert_eq!(at, [&json!(0), &json!(0), &json!(1)]);
        let rules = d["kinds"][0]["map"].as_array().unwrap();
        assert!(rules[0].get(REPEAT).is_none());
        assert_eq!(rules[1][REPEAT], true);
        assert!(rules[2].get(REPEAT).is_none());
        // A kind without a wildcard rule is left exactly as written.
        let mut plain = json!({"kinds": [{"name": "K", "map": [{"from": "a/r"}]}]});
        let before = plain.clone();
        expand(&mut plain);
        assert_eq!(plain, before);
    }

    #[test]
    fn an_extension_expands_on_its_own_and_its_explicit_entry_keeps_its_place() {
        let mut d = doc();
        d["kindExtensions"] = json!([{
            "kind": "Component", "namespace": "q",
            "sources": {"default": ["connector:globex", "connector:*", "connector:*"]},
            "map": [{"from": "*/backstage-entity", "id": "record.id", "set": "{}"}],
        }]);
        d["kinds"][0]["map"] = json!([{"from": "files/file", "id": "record.path", "set": "{}"}]);
        expand(&mut d);
        let ext = &d["kindExtensions"][0];
        assert_eq!(
            ext["sources"]["default"],
            json!(["connector:globex", "connector:acme"])
        );
        assert_eq!(ext["map"].as_array().unwrap().len(), 2);
        // The kind's own rules match no wildcard, so its `connector:*` is left for validate.
        assert_eq!(d["kinds"][0]["identityFrom"], json!(["connector:*"]));
    }

    #[test]
    fn any_source_on_a_rule_means_each_entrys_own_label() {
        let mut d = json!({"connectors": [{"name": "a", "records": ["r"]}],
            "kinds": [{"name": "K", "map": [{"from": "*/r", "source": "connector:*", "id": "x", "set": "{}"}]}]});
        expand(&mut d);
        assert!(d["kinds"][0]["map"][0].get("source").is_none());
        assert_eq!(d["kinds"][0]["map"][0]["from"], "a/r");
    }
}
