//! A manifest that the last release accepted must validate today (docs/design/public-contracts.md).
//! `tests/released/` holds what that release shipped: its schema without the prose, and every
//! example portal it published, loaded with its includes. The schema comparison covers fields no
//! example uses. The examples cover the checks that come after the schema.
//!
//! Three other things that people keep have a schema as well, and get the same comparison:
//! assessments, the messages of a connector and the values of the Helm chart.
//!
//! `scripts/version-packages.sh` rewrites these files at each release, so a change stays free until
//! a release ships it. When a test here fails, keep the old form readable. Edit the files only
//! for a break that a decision record accepts.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SCHEMA: &str = include_str!("released/manifest.schema.json");
const CONNECTOR_MESSAGES: &str = include_str!("released/connector-messages.schema.json");
const ASSESSMENT: &str = include_str!("released/assessment.schema.json");
const CHART: &str = include_str!("released/chart-values.schema.json");
const PORTALS: &str = include_str!("released/portals.ndjson");

/// Reported changes that a person found harmless since the last release, such as a condition that
/// only covers a new option. Say why beside each. Empty this list after a release.
const REVIEWED: [&str; 0] = [];

fn current() -> Value {
    serde_json::from_str(include_str!("../schema/manifest.schema.json")).unwrap()
}

fn released() -> Value {
    serde_json::from_str(SCHEMA).unwrap()
}

/// The schema without what readers see and validators ignore. Inside `properties` and `$defs` a key
/// is a name a manifest uses, so `description` there is a field and stays.
fn bare(schema: &Value, names: bool) -> Value {
    match schema {
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| {
                names
                    || !matches!(
                        k.as_str(),
                        "description" | "title" | "$comment" | "examples"
                    )
            })
            .map(|(k, v)| {
                let inner = !names && matches!(k.as_str(), "properties" | "$defs");
                (k.clone(), bare(v, inner))
            })
            .collect::<Map<_, _>>()
            .into(),
        Value::Array(a) => a.iter().map(|v| bare(v, false)).collect(),
        other => other.clone(),
    }
}

/// What the older schema accepts and the newer one may refuse, as `path: reason`.
struct Comparison<'a> {
    old: &'a Value,
    new: &'a Value,
    seen: BTreeSet<(String, String)>,
    breaks: BTreeSet<String>,
}

impl<'a> Comparison<'a> {
    fn of(old: &'a Value, new: &'a Value) -> BTreeSet<String> {
        let mut c = Comparison {
            old,
            new,
            seen: BTreeSet::new(),
            breaks: BTreeSet::new(),
        };
        c.compare(old, new, "");
        c.breaks
    }

    fn compare(&mut self, old: &'a Value, new: &'a Value, at: &str) {
        let reference = |v: &Value| v["$ref"].as_str().map(str::to_owned);
        if let (Some(a), Some(b)) = (reference(old), reference(new))
            && !self.seen.insert((a, b))
        {
            return;
        }
        let (old, new) = (resolve(self.old, old), resolve(self.new, new));
        if new == &json!({}) || new == &json!(true) {
            return;
        }
        let mut found = |reason: String| self.breaks.insert(format!("{at}: {reason}"));

        let (was, is) = (types(old), types(new));
        if !is.is_empty() && (was.is_empty() || !was.is_subset(&is)) {
            found(format!("type {was:?} is now {is:?}"));
        }
        let (was, is) = (values(old), values(new));
        if let Some(is) = is {
            for value in was.iter().flatten().filter(|v| !is.contains(v)) {
                found(format!("value {value} is gone"));
            }
            if was.is_none() {
                found("any value is now one of a list".into());
            }
        }
        let was: BTreeSet<_> = strings(&old["required"]).collect();
        for name in strings(&new["required"]).filter(|n| !was.contains(n)) {
            found(format!("`{name}` is now required"));
        }
        for (key, tightens) in [
            ("minLength", 1.0),
            ("minItems", 1.0),
            ("minProperties", 1.0),
            ("minimum", 1.0),
            ("maxLength", -1.0),
            ("maxItems", -1.0),
            ("maxProperties", -1.0),
            ("maximum", -1.0),
        ] {
            if let Some(is) = new[key].as_f64()
                && old[key]
                    .as_f64()
                    .is_none_or(|was| (is - was) * tightens > 0.0)
            {
                found(format!("{key} is now {is}"));
            }
        }
        // No cheap way to tell a wider rule from a narrower one, so any change is for a person.
        for key in [
            "pattern",
            "format",
            "uniqueItems",
            "propertyNames",
            "contains",
            "not",
            "allOf",
            "if",
            "then",
            "else",
            "dependentRequired",
            "dependentSchemas",
        ] {
            if !new[key].is_null() && new[key] != old[key] {
                found(format!("{key} changed"));
            }
        }

        let (was, is) = (&old["properties"], &new["properties"]);
        for (name, field) in was.as_object().into_iter().flatten() {
            match is.get(name) {
                Some(now) => self.compare(field, now, &format!("{at}/{name}")),
                // Refused, or read as an unknown name and ignored.
                None => {
                    self.breaks.insert(format!("{at}/{name}: removed"));
                }
            }
        }
        self.nested(old, new, "additionalProperties", at, "*");
        self.nested(old, new, "items", at, "[]");
        for key in ["anyOf", "oneOf"] {
            self.branches(old, new, at, key);
        }
    }

    fn nested(&mut self, old: &'a Value, new: &'a Value, key: &str, at: &str, step: &str) {
        let (was, is) = (&old[key], &new[key]);
        if is.is_null() || was == &json!(false) {
            return;
        }
        if is == &json!(false) || was.is_null() {
            self.breaks
                .insert(format!("{at}/{step}: {key} is stricter"));
            return;
        }
        self.compare(was, is, &format!("{at}/{step}"));
    }

    /// Every older alternative must still be accepted by one of the newer ones. A schema that had
    /// no alternatives counts as one.
    fn branches(&mut self, old: &'a Value, new: &'a Value, at: &str, key: &str) {
        let Some(new) = new[key].as_array() else {
            return;
        };
        let old = old[key]
            .as_array()
            .map_or(std::slice::from_ref(old), Vec::as_slice);
        for (i, was) in old.iter().enumerate() {
            let kept = new.iter().any(|is| {
                let mut c = Comparison {
                    old: self.old,
                    new: self.new,
                    seen: self.seen.clone(),
                    breaks: BTreeSet::new(),
                };
                c.compare(was, is, at);
                c.breaks.is_empty()
            });
            if !kept {
                self.breaks
                    .insert(format!("{at}: {key} alternative {i} is no longer accepted"));
            }
        }
    }
}

fn resolve<'a>(root: &'a Value, schema: &'a Value) -> &'a Value {
    match schema["$ref"].as_str() {
        Some(pointer) => root
            .pointer(pointer.trim_start_matches('#'))
            .unwrap_or_else(|| panic!("{pointer} is not in the schema")),
        None => schema,
    }
}

fn strings(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

fn types(schema: &Value) -> BTreeSet<&str> {
    let mut out: BTreeSet<_> = strings(&schema["type"]).collect();
    out.extend(schema["type"].as_str());
    if out.contains("number") {
        out.insert("integer");
    }
    out
}

fn values(schema: &Value) -> Option<Vec<Value>> {
    match (&schema["const"], schema["enum"].as_array()) {
        (_, Some(list)) => Some(list.clone()),
        (Value::Null, None) => None,
        (one, None) => Some(vec![one.clone()]),
    }
}

#[test]
fn every_field_of_the_released_schema_is_still_accepted() {
    let mut breaks = Comparison::of(&released(), &bare(&current(), false));
    breaks.retain(|b| !REVIEWED.contains(&b.as_str()));
    assert!(
        breaks.is_empty(),
        "a manifest the last release accepted may be refused: {breaks:#?}"
    );
}

/// Connectors, assessments and chart values that the last release accepted.
#[test]
fn every_field_of_the_other_released_schemas_is_still_accepted() {
    for (name, released, current) in [
        (
            "connector messages",
            CONNECTOR_MESSAGES,
            include_str!("../schema/connector-messages.schema.json"),
        ),
        (
            "assessments",
            ASSESSMENT,
            include_str!("../schema/assessment.schema.json"),
        ),
        (
            "values of the Helm chart",
            CHART,
            include_str!("../../../charts/seikika/values.schema.json"),
        ),
    ] {
        let parse = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let breaks = Comparison::of(&parse(released), &bare(&parse(current), false));
        assert!(breaks.is_empty(), "{name}: {breaks:#?}");
    }
}

/// An object that takes any name ignores a renamed field instead of refusing it.
#[test]
fn a_field_removed_from_an_open_object_is_caught() {
    let released: Value = serde_json::from_str(CONNECTOR_MESSAGES).unwrap();
    let mut now = released.clone();
    let errors = "/$defs/complete/properties/errors/items/properties";
    let errors = now.pointer_mut(errors).unwrap().as_object_mut().unwrap();
    errors.remove("retry_after").unwrap();
    assert!(!Comparison::of(&released, &now).is_empty());
}

/// The errors `seikika validate` finds in a portal of the release, from its files as published.
fn errors(files: &Map<String, Value>) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text.as_str().unwrap()).unwrap();
    }
    match seikika_model::validate_portal(dir.path()) {
        Ok(report) => report
            .errors
            .iter()
            .map(|d| format!("{} {}", d.code, d.path))
            .collect(),
        Err(error) => vec![error.to_string()],
    }
}

#[test]
fn every_portal_of_the_release_still_validates() {
    let portals: Vec<Value> = PORTALS
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(portals.len() >= 10, "only {} portals", portals.len());
    let failures: Vec<_> = portals
        .iter()
        .map(|p| (&p["path"], errors(p["files"].as_object().unwrap())))
        .filter(|(_, errors)| !errors.is_empty())
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Seeded changes: each one refuses a manifest the released schema accepted.
#[test]
fn a_breaking_change_to_the_schema_is_caught() {
    type Change = fn(&mut Value);
    let cases: [(&str, Change); 9] = [
        ("/kinds: removed", |s| {
            s["properties"].as_object_mut().unwrap().remove("kinds");
        }),
        (": `kinds` is now required", |s| {
            s["required"].as_array_mut().unwrap().push(json!("kinds"));
        }),
        ("/portal/title: type", |s| {
            s["properties"]["portal"]["properties"]["title"]["type"] = json!("integer");
        }),
        ("/lifecycle: any value", |s| {
            s["$defs"]["lifecycle"] = json!({"enum": ["experimental"]});
        }),
        ("pattern changed", |s| {
            s["$defs"]["name"]["pattern"] = json!("^[a-z]+$");
        }),
        ("/portal/title: maxLength is now 5", |s| {
            s["properties"]["portal"]["properties"]["title"]["maxLength"] = json!(5);
        }),
        ("/apiVersion: value", |s| {
            s["properties"]["apiVersion"] = json!({"const": "seikika.com/v1"});
        }),
        ("/kinds: minItems is now 1", |s| {
            s["properties"]["kinds"]["minItems"] = json!(1);
        }),
        ("allOf changed", |s| {
            s["allOf"] = json!([{"required": ["kinds"]}]);
        }),
    ];
    let released = released();
    for (want, change) in cases {
        let mut now = released.clone();
        change(&mut now);
        let breaks = Comparison::of(&released, &now);
        assert!(
            breaks.iter().any(|b| b.contains(want)),
            "{want} was not caught: {breaks:#?}"
        );
    }
}

#[test]
fn an_addition_to_the_schema_is_allowed() {
    let released = released();
    let mut now = released.clone();
    now["properties"]["novelty"] = json!({"type": "string", "minLength": 3});
    now["properties"]["apiVersion"] = json!({"enum": ["seikika.com/v1alpha1", "seikika.com/v1"]});
    let title = &mut now["properties"]["portal"]["properties"]["title"];
    *title = json!({"oneOf": [title.take(), {"type": "object"}]});
    let breaks = Comparison::of(&released, &now);
    assert!(breaks.is_empty(), "{breaks:#?}");
}

/// The files under `dir`, by their path in the portal: the text of data files, and an empty one
/// for the rest, whose presence is all validation asks for.
fn collect(portal: &Path, dir: &Path, files: &mut Map<String, Value>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if path.ends_with("node_modules") {
            continue;
        } else if path.is_dir() {
            collect(portal, &path, files);
        } else {
            let data = ["yaml", "yml", "json", "ndjson", "fga"].contains(&extension);
            let text = data.then(|| std::fs::read_to_string(&path).unwrap());
            let name = path.strip_prefix(portal).unwrap().to_str().unwrap();
            files.insert(name.to_owned(), text.unwrap_or_default().into());
        }
    }
}

/// Rewrites `tests/released/` from this checkout. `scripts/version-packages.sh` runs every test
/// named `write_released`. `SEIKIKA_RELEASED_FROM` names another checkout, for an older release.
#[test]
#[ignore = "scripts/version-packages.sh runs this at release: rewrites tests/released/"]
fn write_released_manifest() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root =
        std::env::var_os("SEIKIKA_RELEASED_FROM").map_or_else(|| here.join("../.."), PathBuf::from);
    let out = here.join("tests/released");
    let schemas = "crates/seikika-model/schema";
    for (dir, file, name) in [
        (schemas, "manifest", "manifest"),
        (schemas, "connector-messages", "connector-messages"),
        (schemas, "assessment", "assessment"),
        ("charts/seikika", "values", "chart-values"),
    ] {
        let schema = root.join(dir).join(format!("{file}.schema.json"));
        let name = format!("{name}.schema.json");
        let schema: Value =
            serde_json::from_str(&std::fs::read_to_string(schema).unwrap()).unwrap();
        let text = serde_json::to_string_pretty(&bare(&schema, false)).unwrap() + "\n";
        std::fs::write(out.join(name), text).unwrap();
    }

    let mut portals: Vec<_> = std::fs::read_dir(root.join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("seikika.yaml").is_file())
        .collect();
    portals.sort();
    let mut lines = String::new();
    for portal in portals {
        // A package comes from outside the example, so those that include one are left out.
        let alone = |source: seikika_model::Source| source.packages.is_empty();
        if !seikika_model::load::load(&portal).is_ok_and(alone) {
            continue;
        }
        let mut files = Map::new();
        collect(&portal, &portal, &mut files);
        let name = portal.strip_prefix(&root).unwrap();
        assert_eq!(errors(&files), [""; 0], "{}", name.display());
        lines += &json!({"path": name, "files": files}).to_string();
        lines.push('\n');
    }
    std::fs::write(out.join("portals.ndjson"), lines).unwrap();
}
