//! Internal corpus of misconfigured organizations (tests/failing/*.yaml). Each case is the valid
//! `_base.yaml` plus one deliberate fault, and pins every signal the harness reports for it: scenario
//! issues, per-portal manifest and derive diagnostics, federated-view findings and failed checks
//! (`seikika_org::issues::signals`). A case that stops failing, or fails differently, is a change
//! to review. Nothing here is published: the site's catalog reads only `examples/`.
//!
//! A case file:
//!
//! ```yaml
//! why: what is wrong and what a reader should do about it
//! patch:                      # JSON pointer → value; null removes; `+/pointer` appends to a list
//!   /portals/squad/owner: ghost
//! expect: ["issue error portal.owner-unknown"]
//! ```
//!
//! `PROBE=1 cargo test -p seikika-org --test failing_scenarios probe -- --nocapture` prints what
//! each case produces, for writing its `expect`.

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

fn signals(doc: &Value) -> BTreeSet<String> {
    let result = seikika_org::evaluate_text(&serde_norway::to_string(doc).unwrap());
    seikika_org::issues::signals(&result)
}

fn cases() -> Vec<(String, Value)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir())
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

fn patched(base: &Value, name: &str, case: &Value) -> Value {
    let mut doc = base.clone();
    seikika_org::corpus::apply(
        &mut doc,
        case["patch"]
            .as_object()
            .unwrap_or_else(|| panic!("{name}: no patch")),
    );
    doc
}

#[test]
fn the_baseline_is_valid_and_silent() {
    let base = read(&dir().join("_base.yaml"));
    let result = seikika_org::evaluate_text(&serde_norway::to_string(&base).unwrap());
    assert_eq!(result["ok"], true, "{result:#}");
    let got = seikika_org::issues::signals(&result);
    assert!(got.is_empty(), "{got:#?}");
    // The baseline also holds with many squads.
    let mut many = base.clone();
    many["squads"]["count"] = 6.into();
    let got = signals(&many);
    assert!(got.is_empty(), "{got:#?}");
}

#[test]
fn every_misconfiguration_fails_exactly_as_pinned() {
    let base = read(&dir().join("_base.yaml"));
    let cases = cases();
    assert!(
        cases.len() >= 60,
        "the corpus shrank: {} cases",
        cases.len()
    );
    let mut failures = Vec::new();
    for (name, case) in cases {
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
            "{name}: a failing case must expect a signal"
        );
        let got = signals(&patched(&base, &name, &case));
        if got != want {
            failures.push(format!(
                "{name}\n    expected {want:#?}\n    got      {got:#?}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn probe() {
    if std::env::var_os("PROBE").is_none() {
        return;
    }
    let base = read(&dir().join("_base.yaml"));
    for (name, case) in cases() {
        println!("{name}: {:?}", signals(&patched(&base, &name, &case)));
    }
}
