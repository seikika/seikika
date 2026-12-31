//! Internal corpus of misconfigured manifests (tests/failing/*.yaml). Each case is the valid
//! `_base.yaml` plus one deliberate fault, and pins every diagnostic `validate_manifest` gives for
//! it, as `code path`. A case that no longer fails, or fails differently, is a change to review.
//! `tests/passing/*.yaml` are valid variants of the same baseline, with `warn` in place of
//! `expect`.
//!
//! A case file:
//!
//! ```yaml
//! why: what is wrong and what a reader should do about it
//! patch:                      # JSON pointer → value; null removes; `+/pointer` appends to an array
//!   /kindExtensions/0/namespace: Ci
//! expect: ["schema /kindExtensions/0/namespace"]
//! ```

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/failing")
}

fn read(path: &std::path::Path) -> Value {
    serde_norway::from_str(&std::fs::read_to_string(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn apply(doc: &mut Value, patch: &serde_json::Map<String, Value>) {
    for (pointer, value) in patch {
        if let Some(array) = pointer.strip_prefix('+') {
            doc.pointer_mut(array)
                .unwrap_or_else(|| panic!("no array at {array}"))
                .as_array_mut()
                .unwrap_or_else(|| panic!("{array} is not an array"))
                .push(value.clone());
            continue;
        }
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        let key = &key.replace("~1", "/").replace("~0", "~");
        let parent = doc
            .pointer_mut(parent)
            .unwrap_or_else(|| panic!("no parent for {pointer}"));
        match parent {
            Value::Object(map) if value.is_null() => {
                assert!(map.remove(key).is_some(), "nothing to remove at {pointer}");
            }
            Value::Object(map) => {
                map.insert(key.to_owned(), value.clone());
            }
            Value::Array(items) if value.is_null() => {
                items.remove(key.parse::<usize>().unwrap());
            }
            Value::Array(items) => items[key.parse::<usize>().unwrap()] = value.clone(),
            _ => panic!("{pointer}: parent is not a container"),
        }
    }
}

fn diagnostics(doc: &Value) -> BTreeSet<String> {
    let (_, errors) = seikika_model::validate_manifest(doc, "failing.yaml");
    errors
        .iter()
        .map(|d| format!("{} {}", d.code, d.path))
        .collect()
}

fn cases() -> Vec<(String, Value)> {
    cases_in(&dir())
}

fn cases_in(dir: &std::path::Path) -> Vec<(String, Value)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('_'))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                read(&p),
            )
        })
        .collect()
}

#[test]
fn the_baseline_is_valid() {
    let errors = diagnostics(&read(&dir().join("_base.yaml")));
    assert!(errors.is_empty(), "{errors:#?}");
}

/// Valid variants (tests/passing/*.yaml): the same baseline with one deliberate change that must
/// validate, and the warnings it pins (`warn`, as `code path`), which do not fail validation.
#[test]
fn every_valid_variant_validates_with_exactly_its_warnings() {
    let base = read(&dir().join("_base.yaml"));
    let passing = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/passing");
    let mut failures = Vec::new();
    for (name, case) in cases_in(&passing) {
        assert!(
            case["why"].as_str().is_some_and(|w| !w.is_empty()),
            "{name}: say why in `why`"
        );
        let mut doc = base.clone();
        apply(&mut doc, case["patch"].as_object().unwrap());
        let (manifest, errors) = seikika_model::validate_manifest(&doc, "passing.yaml");
        let want: BTreeSet<String> = case["warn"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: no warn"))
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect();
        let got: BTreeSet<String> = manifest
            .map(|m| {
                let mut w = seikika_model::validate::optional_evidence(&m, "passing.yaml");
                w.extend(seikika_model::validate::approvers_by_login(
                    &m,
                    "passing.yaml",
                ));
                w.extend(seikika_model::validate::without_effect(&m, "passing.yaml"));
                w.extend(seikika_model::validate::left_out_of_the_ui(
                    &m,
                    "passing.yaml",
                ));
                w
            })
            .unwrap_or_default()
            .iter()
            .map(|d| format!("{} {}", d.code, d.path))
            .collect();
        if !errors.is_empty() || got != want {
            failures.push(format!(
                "{name}\n    errors   {errors:#?}\n    expected warnings {want:#?}\n    got      {got:#?}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn every_misconfiguration_fails_exactly_as_pinned() {
    let base = read(&dir().join("_base.yaml"));
    let mut failures = Vec::new();
    let cases = cases();
    assert!(
        cases.len() >= 40,
        "the corpus shrank: {} cases",
        cases.len()
    );
    for (name, case) in cases {
        let mut doc = base.clone();
        apply(
            &mut doc,
            case["patch"]
                .as_object()
                .unwrap_or_else(|| panic!("{name}: no patch")),
        );
        let want: BTreeSet<String> = case["expect"]
            .as_array()
            .unwrap_or_else(|| panic!("{name}: no expect"))
            .iter()
            .map(|e| e.as_str().unwrap().to_owned())
            .collect();
        assert!(
            case["why"].as_str().is_some_and(|w| !w.is_empty()),
            "{name}: say why in `why`"
        );
        assert!(
            !want.is_empty(),
            "{name}: a failing case must expect a diagnostic"
        );
        let got = diagnostics(&doc);
        if got != want {
            failures.push(format!(
                "{name}\n    expected {want:#?}\n    got      {got:#?}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// `PROBE=1 cargo test -p seikika-model --test failing_manifests probe -- --nocapture`: print what
/// each case produces, for writing its `expect`.
#[test]
fn probe() {
    if std::env::var_os("PROBE").is_none() {
        return;
    }
    let base = read(&dir().join("_base.yaml"));
    for (name, case) in cases() {
        let mut doc = base.clone();
        apply(&mut doc, case["patch"].as_object().unwrap());
        println!("{name}: {:?}", diagnostics(&doc));
    }
}
