//! The reserved kinds' contract, checked without judgement. Three decisions govern what the core
//! may do to the kinds it reserves, and each has deterministic guards here
//! (`.seikika/guards/reserved-kinds.yaml` lists them, docs/design/assessment-trust.md §2):
//!
//! | Decision | Guard | Code |
//! |---|---|---|
//! | D01M91JBXQ58ZQ5ECCKPE4DJB9W: the list stays small | exactly the decided kinds | `reserved.count` |
//! | D01M91JBYV2Z4TGTJ6YQ1XVXJ61: expand, migrate, contract | no released field or relation removed unless it was deprecated first | `reserved.removed` |
//! | D01M91JBYV2Z4TGTJ6YQ1XVXJ61: a type never changes in place | no released field retyped, no relation retargeted | `reserved.retyped` |
//! | D01M91JBZYCJTWTDF6KFTVT5YPK: the core measures, packages judge | the file declares kinds and nothing else | `reserved.judgement` |
//! | D01M91JBXQ58ZQ5ECCKPE4DJB9W: the core owns their meaning | every kind and field is described and typed, and each kind has its `docs` | `reserved.undescribed` |
//!
//! One guard has no decision yet: `reserved.reidentified`, a released kind that builds its IDs another way.
//! Links, waivers and assessments name those entities (`reserved-ids` in
//! `.seikika/contracts/behaviors-reserved-kinds.yaml`).
//!
//! The released shape is `reserved/released.json`, written at each release
//! (`docs/RELEASING.md`). Comparing with it, not with the last commit, lets a change add and rename
//! freely until a release ships it.

use serde_json::{Map, Value, json};

/// The reserved kinds the decisions name. Adding one takes a decision
/// (D01M91JBXQ58ZQ5ECCKPE4DJB9W) and a change here. `Language` and `Unit` came with
/// D01M9CRSW2S96VQCG91H9CDSGZN.
pub const DECIDED: [&str; 15] = [
    "Portal",
    "Scorecard",
    "Rule",
    "Kind",
    "Field",
    "PortalConnector",
    "Rubric",
    "Track",
    "Campaign",
    "Assessment",
    "Action",
    "Language",
    "Unit",
    "Group",
    "User",
];

const RELEASED: &str = include_str!("../../reserved/released.json");

/// The shape a release promises: each kind's fields (type, list item type, deprecation) and
/// relations (target, cardinality). Descriptions and feeds can change in any release.
pub fn shape(kinds: &[Value]) -> Value {
    let mut out = Map::new();
    for k in kinds {
        let Some(name) = k["name"].as_str() else {
            continue;
        };
        let mut fields = Map::new();
        for (f, d) in k["fields"].as_object().into_iter().flatten() {
            let mut field = json!({"type": d["type"]});
            if let Some(items) = d.get("items") {
                field["items"] = items.clone();
            }
            if d.get("deprecated").is_some() {
                field["deprecated"] = json!(true);
            }
            fields.insert(f.clone(), field);
        }
        // Links, waivers and assessments name these entities, so how an ID is built is released too.
        let ids: Vec<&Value> = k["map"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| &m["id"])
            .collect();
        let mut relations = Map::new();
        for (r, d) in k["relations"].as_object().into_iter().flatten() {
            relations.insert(
                r.clone(),
                json!({"to": d["to"], "many": d["many"].as_bool().unwrap_or(true)}),
            );
        }
        out.insert(
            name.to_owned(),
            json!({"fields": fields, "relations": relations, "ids": ids}),
        );
    }
    Value::Object(out)
}

/// The shape of the last release (`{"release": …, "kinds": …}`).
pub fn released() -> Value {
    serde_json::from_str(RELEASED).expect("reserved/released.json parses")
}

/// Every breach of the contract in a reserved-kinds document (`{kinds: [...]}`), compared with a
/// released shape: `(code, message)`, in a stable order.
pub fn problems(doc: &Value, released: &Value) -> Vec<(&'static str, String)> {
    let kinds = doc["kinds"].as_array().cloned().unwrap_or_default();
    let mut out = judgement(doc);
    out.extend(count(&kinds));
    out.extend(undescribed(&kinds));
    out.extend(breaking(&shape(&kinds), released));
    out
}

type Problems = Vec<(&'static str, String)>;

/// `reserved.judgement`: anything beside `kinds` in the file.
fn judgement(doc: &Value) -> Problems {
    doc.as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .filter(|k| *k != "kinds")
        .map(|key| {
            (
                "reserved.judgement",
                format!(
                    "the reserved kinds' file declares `{key}`: the core ships facts only; \
                     scorecards, rubrics, thresholds and waivers belong to a package \
                     (D01M91JBZYCJTWTDF6KFTVT5YPK)"
                ),
            )
        })
        .collect()
}

/// `reserved.count`: a kind beyond the decided list, or a decided kind missing.
fn count(kinds: &[Value]) -> Problems {
    let names: Vec<&str> = kinds.iter().filter_map(|k| k["name"].as_str()).collect();
    let extra = names.iter().filter(|n| !DECIDED.contains(n)).map(|name| {
        format!(
            "{name} is not one of the {} reserved kinds the decisions name; a kind is reserved \
             only when core code depends on its meaning, and adding one takes a new decision \
             (D01M91JBXQ58ZQ5ECCKPE4DJB9W)",
            DECIDED.len()
        )
    });
    let missing = DECIDED.iter().filter(|n| !names.contains(n)).map(|name| {
        format!(
            "{name} is a decided reserved kind but isn't declared; removing one takes a new \
             decision (D01M91JBXQ58ZQ5ECCKPE4DJB9W)"
        )
    });
    extra
        .chain(missing)
        .map(|m| ("reserved.count", m))
        .collect()
}

fn blank(v: &Value) -> bool {
    v.as_str().is_none_or(|s| s.trim().is_empty())
}

/// `reserved.undescribed`: a kind without a description or part of its `docs`, a field without a type or description.
fn undescribed(kinds: &[Value]) -> Problems {
    let mut out = Vec::new();
    for k in kinds {
        let name = k["name"].as_str().unwrap_or("?");
        if blank(&k["description"]) {
            out.push(format!("{name} has no description"));
        }
        for part in ["id", "question", "source"] {
            if blank(&k["docs"][part]) {
                out.push(format!("{name} has no docs.{part}"));
            }
        }
        for (f, d) in k["fields"].as_object().into_iter().flatten() {
            if d["type"].as_str().is_none() {
                out.push(format!("{name}.{f} has no type"));
            }
            if blank(&d["description"]) {
                out.push(format!("{name}.{f} has no description"));
            }
        }
    }
    out.into_iter()
        .map(|m| ("reserved.undescribed", m))
        .collect()
}

/// `reserved.removed`, `reserved.retyped` and `reserved.reidentified`: the shipped shape against the released one.
fn breaking(now: &Value, released: &Value) -> Problems {
    let mut out = Vec::new();
    for (name, was) in released["kinds"].as_object().into_iter().flatten() {
        let Some(is) = now.get(name) else {
            continue; // reported as reserved.count
        };
        for id in was["ids"].as_array().into_iter().flatten() {
            if !is["ids"].as_array().is_some_and(|now| now.contains(id)) {
                out.push((
                    "reserved.reidentified",
                    format!(
                        "{name} no longer builds an ID as `{id}`; links, waivers and \
                         assessments written for the last release name it that way"
                    ),
                ));
            }
        }
        for (f, old) in was["fields"].as_object().into_iter().flatten() {
            out.extend(field_change(name, f, old, is["fields"].get(f)));
        }
        for (r, old) in was["relations"].as_object().into_iter().flatten() {
            out.extend(relation_change(name, r, old, is["relations"].get(r)));
        }
    }
    out
}

fn field_change(
    kind: &str,
    f: &str,
    old: &Value,
    new: Option<&Value>,
) -> Option<(&'static str, String)> {
    match new {
        None if old["deprecated"] != true => Some((
            "reserved.removed",
            format!(
                "{kind}.{f} was released and is gone; mark it `deprecated` for at least one \
                 minor release and remove it only in a major one (D01M91JBYV2Z4TGTJ6YQ1XVXJ61)"
            ),
        )),
        Some(new) if new["type"] != old["type"] || new["items"] != old["items"] => Some((
            "reserved.retyped",
            format!(
                "{kind}.{f} changed type in place; add a field with a new name and deprecate \
                 this one (D01M91JBYV2Z4TGTJ6YQ1XVXJ61)"
            ),
        )),
        _ => None,
    }
}

fn relation_change(
    kind: &str,
    r: &str,
    old: &Value,
    new: Option<&Value>,
) -> Option<(&'static str, String)> {
    match new {
        None => Some((
            "reserved.removed",
            format!("relation {kind}.{r} was released and is gone (D01M91JBYV2Z4TGTJ6YQ1XVXJ61)"),
        )),
        Some(new) if new != old => Some((
            "reserved.retyped",
            format!(
                "relation {kind}.{r} changed target or cardinality in place \
                 (D01M91JBYV2Z4TGTJ6YQ1XVXJ61)"
            ),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Value {
        serde_norway::from_str(super::super::KINDS).unwrap()
    }

    fn codes(doc: &Value) -> Vec<&'static str> {
        problems(doc, &released())
            .into_iter()
            .map(|p| p.0)
            .collect()
    }

    fn kind<'a>(doc: &'a mut Value, name: &str) -> &'a mut Value {
        doc["kinds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|k| k["name"] == name)
            .unwrap()
    }

    #[test]
    fn the_shipped_kinds_keep_the_contract() {
        let found = problems(&shipped(), &released());
        assert!(found.is_empty(), "{found:#?}");
    }

    /// Writes `reserved/released.json` from the shipped file. Run at release with
    /// `SEIKIKA_RELEASE=vX.Y.Z cargo test -p seikika-model write_released -- --ignored`.
    #[test]
    #[ignore = "scripts/version-packages.sh runs this at release: rewrites reserved/released.json"]
    fn write_released() {
        let release = std::env::var("SEIKIKA_RELEASE").expect("SEIKIKA_RELEASE names the release");
        let doc =
            json!({"release": release, "kinds": shape(shipped()["kinds"].as_array().unwrap())});
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/reserved/released.json");
        let text = serde_json::to_string_pretty(&doc).unwrap() + "\n";
        std::fs::write(path, text).unwrap();
    }

    // Seeded violations: each breach the decisions forbid, made on a copy of the shipped file.
    // The guard is measured by how many of them it catches (assessment-trust.md §2).

    #[test]
    fn an_undecided_sixteenth_kind_is_caught() {
        let mut doc = shipped();
        doc["kinds"].as_array_mut().unwrap().push(json!({
            "name": "Waiver", "description": "An accepted failure.", "fields": {},
            "docs": {"id": "waiver:<name>", "question": "What is accepted?", "source": "A package."}
        }));
        assert_eq!(codes(&doc), ["reserved.count"]);
    }

    #[test]
    fn a_dropped_kind_is_caught() {
        let mut doc = shipped();
        doc["kinds"]
            .as_array_mut()
            .unwrap()
            .retain(|k| k["name"] != "Track");
        assert!(codes(&doc).contains(&"reserved.count"));
    }

    #[test]
    fn a_removed_field_is_caught_unless_deprecated_first() {
        let mut doc = shipped();
        kind(&mut doc, "Rubric")["fields"]
            .as_object_mut()
            .unwrap()
            .remove("hash");
        assert_eq!(codes(&doc), ["reserved.removed"]);

        let mut released = released();
        released["kinds"]["Rubric"]["fields"]["hash"]["deprecated"] = json!(true);
        assert!(problems(&doc, &released).is_empty());
    }

    #[test]
    fn a_retyped_field_or_relation_is_caught() {
        let mut doc = shipped();
        kind(&mut doc, "Scorecard")["fields"]["rules"]["type"] = json!("string");
        assert_eq!(codes(&doc), ["reserved.retyped"]);

        let mut doc = shipped();
        kind(&mut doc, "Rule")["relations"]["ruleOf"]["to"] = json!("Kind");
        assert_eq!(codes(&doc), ["reserved.retyped"]);
    }

    #[test]
    fn a_new_way_to_build_an_id_is_caught() {
        let mut doc = shipped();
        kind(&mut doc, "Rubric")["map"][0]["id"] = json!("'question-set:' + record.name");
        assert_eq!(codes(&doc), ["reserved.reidentified"]);
    }

    #[test]
    fn a_threshold_in_the_core_is_caught() {
        let mut doc = shipped();
        doc["scorecards"] = json!([{"name": "short-titles"}]);
        assert_eq!(codes(&doc), ["reserved.judgement"]);
    }

    #[test]
    fn an_undescribed_field_is_caught() {
        let mut doc = shipped();
        kind(&mut doc, "Track")["fields"]["extra"] = json!({"type": "string"});
        assert_eq!(codes(&doc), ["reserved.undescribed"]);
    }

    #[test]
    fn a_kind_without_its_docs_is_caught() {
        let mut doc = shipped();
        kind(&mut doc, "Track")["docs"]["source"] = json!(" ");
        assert_eq!(codes(&doc), ["reserved.undescribed"]);
    }

    #[test]
    fn adding_a_described_field_is_allowed() {
        let mut doc = shipped();
        kind(&mut doc, "Track")["fields"]["extra"] =
            json!({"type": "string", "description": "Something new."});
        assert!(codes(&doc).is_empty());
    }
}
