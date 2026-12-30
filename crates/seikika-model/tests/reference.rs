//! M0 exit criteria (docs/v1-spec.md §3): the reference portal validates cleanly, and every
//! negative case in tests/cases.json is rejected with its expected diagnostic code.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn reference() -> PathBuf {
    repo().join("examples/reference-portal")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn scratch_copy() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "seikika-m0-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&reference(), &dir);
    dir
}

/// Set (or, with `null`, remove) the value at a JSON pointer, creating the final key if needed.
fn set_pointer(doc: &mut Value, pointer: &str, value: &Value) {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = doc
        .pointer_mut(parent)
        .unwrap_or_else(|| panic!("no parent for {pointer}"));
    match parent {
        Value::Object(map) => {
            if value.is_null() {
                assert!(map.remove(key).is_some(), "nothing to remove at {pointer}");
            } else {
                map.insert(key.to_string(), value.clone());
            }
        }
        Value::Array(items) => items[key.parse::<usize>().unwrap()] = value.clone(),
        _ => panic!("{pointer}: parent is not a container"),
    }
}

#[test]
fn reference_portal_is_valid() {
    let report = seikika_model::validate_portal(&reference()).unwrap();
    assert!(report.ok(), "unexpected errors: {:#?}", report.errors);
    assert_eq!(report.messages, 29, "fixture message count");
}

#[test]
fn negative_cases_are_rejected() {
    let cases: Value = serde_json::from_str(include_str!("cases.json")).unwrap();
    let mut failures = Vec::new();
    for case in cases["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let code = case["code"].as_str().unwrap();
        let dir = scratch_copy();
        if let Some(sets) = case.get("set").and_then(Value::as_object) {
            let path = dir.join("seikika.yaml");
            let mut doc: Value =
                serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for (pointer, value) in sets {
                set_pointer(&mut doc, pointer, value);
            }
            std::fs::write(&path, serde_norway::to_string(&doc).unwrap()).unwrap();
        }
        if let Some(fx) = case.get("fixture") {
            let path = dir.join(fx["file"].as_str().unwrap());
            let mut text = std::fs::read_to_string(&path).unwrap();
            text.push_str(&serde_json::to_string(&fx["line"]).unwrap());
            text.push('\n');
            std::fs::write(&path, text).unwrap();
        }
        let report = seikika_model::validate_portal(&dir).unwrap();
        let says = case["message"].as_str().unwrap_or_default();
        if !report
            .errors
            .iter()
            .any(|d| d.code == code && d.message.contains(says))
        {
            failures.push(format!(
                "{name}: expected {code} saying {says:?}, got {:?}",
                report.errors
            ));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn include_merges_policy_files() {
    let dir = scratch_copy();
    let declared =
        || serde_json::to_vec(&seikika_model::load::load(&dir).unwrap().declared()).unwrap();
    let original = declared();
    let path = dir.join("seikika.yaml");
    let mut doc: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let policies = doc.as_object_mut().unwrap().remove("policies").unwrap();
    doc["include"] = serde_json::json!(["policies/*.yaml"]);
    std::fs::write(&path, serde_norway::to_string(&doc).unwrap()).unwrap();
    std::fs::create_dir_all(dir.join("policies")).unwrap();
    std::fs::write(
        dir.join("policies/approved-apps.yaml"),
        serde_norway::to_string(&serde_json::json!({ "policies": policies })).unwrap(),
    )
    .unwrap();
    assert_eq!(
        declared(),
        original,
        "splitting policies changed the canonical document"
    );
    let report = seikika_model::validate_portal(&dir).unwrap();
    assert!(report.ok(), "{:#?}", report.errors);
    assert_eq!(
        report.included,
        vec!["policies/approved-apps.yaml".to_string()]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn errors_in_included_files_name_the_file() {
    let dir = scratch_copy();
    let path = dir.join("seikika.yaml");
    let mut doc: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut cards = doc.as_object_mut().unwrap().remove("scorecards").unwrap();
    // Keep the first scorecard in the root file, so the included ones land at shifted indices.
    let first = cards.as_array_mut().unwrap().remove(0);
    doc["scorecards"] = serde_json::json!([first]);
    doc["include"] = serde_json::json!(["cards/*.yaml"]);
    cards[0]["rules"][0]["check"] = serde_json::json!("entity.x >");
    std::fs::write(&path, serde_norway::to_string(&doc).unwrap()).unwrap();
    std::fs::create_dir_all(dir.join("cards")).unwrap();
    std::fs::write(
        dir.join("cards/more.yaml"),
        serde_norway::to_string(&serde_json::json!({ "scorecards": cards })).unwrap(),
    )
    .unwrap();
    let report = seikika_model::validate_portal(&dir).unwrap();
    let e = report
        .errors
        .iter()
        .find(|d| d.code == "cel.syntax")
        .expect("a CEL error");
    assert_eq!(
        (e.file.as_str(), e.path.as_str()),
        ("cards/more.yaml", "/scorecards/0/rules/0/check")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A kind in a shared fragment is valid in a portal that declares its connector and not in one
/// that omits it; the error there names the portal file to edit, not only the fragment (#313).
#[test]
fn a_shared_kind_names_the_portal_missing_its_connector() {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "seikika-shared-kind-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |rel: &str, body: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    write(
        "shared/kinds.yaml",
        "kinds:\n  - name: Thing\n    identityFrom: [connector:things]\n    fields: {name: {type: string}}\n    sources: {default: [connector:things]}\n    map: [{from: things/thing, id: \"'thing:' + record.name\", set: \"{'name': record.name}\"}]\n",
    );
    let portal = |name: &str, connectors: &str| {
        format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: {name}, title: T, owner: group:maintainers, seikika: \"0.1\"}}\ninclude: [../shared/kinds.yaml]\n{connectors}"
        )
    };
    write(
        "main/seikika.yaml",
        &portal(
            "main",
            "connectors:\n  - {name: things, package: builtin:workspace, runtime: in-image, records: [thing]}\n",
        ),
    );
    write("small/seikika.yaml", &portal("small", ""));

    assert!(
        seikika_model::validate_portal(&dir.join("main"))
            .unwrap()
            .ok()
    );
    let small = seikika_model::validate_portal(&dir.join("small")).unwrap();
    let error = small
        .errors
        .iter()
        .find(|d| d.code == "xref.map-from")
        .expect("the small portal lacks the connector");
    assert_eq!(error.file, "../shared/kinds.yaml");
    assert!(
        error.message.contains("that seikika.yaml does not declare"),
        "{}",
        error.message
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn connector_fixture_distinguishes_a_lone_surrogate_from_a_valid_pair() {
    // Python and JavaScript can hold a lone surrogate in a string. A JSON encoder
    // can escape it on the wire even though the host cannot ingest that record.
    let portal = tempfile::tempdir().unwrap();
    let fixtures = portal.path().join("fixtures");
    std::fs::create_dir(&fixtures).unwrap();
    let bad = r#"{"type":"record","kind":"item","externalId":"item:a","data":{"title":"\ud800"}}"#;
    let good =
        r#"{"type":"record","kind":"item","externalId":"item:b","data":{"title":"\ud83d\ude80"}}"#;
    std::fs::write(
        fixtures.join("example.ndjson"),
        format!("{bad}\n\n{good}\n"),
    )
    .unwrap();

    let (frames, errors) = seikika_model::messages::validate_fixtures(portal.path(), None);
    assert_eq!(frames, 2);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, "fixture.json");
    assert_eq!(errors[0].file, "fixtures/example.ndjson");
    assert_eq!(errors[0].path, ":1");
}

#[test]
fn validates_each_direction_from_the_previous_destination() {
    let mut doc = seikika_model::load::load(&reference()).unwrap().document;
    let idx = doc["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .position(|k| k["name"] == "Repository")
        .unwrap();
    let field = serde_json::json!({
        "type":"list","items":"string","facet":"operator",
        "traverse":["^installedOn","installedOn"], "computed":"paths.map(p,p[1].id)"
    });
    doc["kinds"][idx]["fields"]["peers"] = field;
    let (manifest, errors) = seikika_model::validate_manifest(&doc, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let m = manifest.unwrap();
    let start = std::collections::BTreeSet::from(["Repository"]);
    let apps = m.relation_step(&start, "^installedOn");
    assert!(apps.contains("GitHubAppInstallation"));
    assert_eq!(m.relation_step(&apps, "installedOn"), start);
    assert!(m.relation_step(&start, "installedOn").is_empty());
    for steps in [
        serde_json::json!(["^installedOn", "^installedOn"]),
        serde_json::json!(["missing"]),
    ] {
        doc["kinds"][idx]["fields"]["peers"]["traverse"] = steps;
        let (_, diagnostics) = seikika_model::validate_manifest(&doc, "seikika.yaml");
        assert!(
            diagnostics.iter().any(|d| d.code == "xref.traverse"),
            "{diagnostics:?}"
        );
    }
}

/// What a portal adds to a package's kind is wrong in the portal's file, not in the package's.
#[test]
fn a_mistake_in_an_extension_names_the_file_with_the_extension() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("kinds.yaml"),
        "kinds:\n  - name: Thing\n    identityFrom: [connector:things]\n    fields: {name: {type: string}}\n    \
         sources: {default: [connector:things]}\n    \
         map: [{from: things/thing, id: \"'thing:' + record.name\", set: \"{'name': record.name}\"}]\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("seikika.yaml"),
        "apiVersion: seikika.com/v1alpha1\nportal: {name: p, owner: group:o, seikika: \"0.1\"}\ninclude: [kinds.yaml]\n\
         connectors: [{name: things, package: 'builtin:git-files', runtime: remote, records: [thing]}]\n\
         kindExtensions:\n  - kind: Thing\n    namespace: ci\n    fields: {green: {type: boolean}}\n    \
         map: [{from: gone/run, id: \"'thing:' + record.name\", set: \"{'green': record.green}\"}]\n",
    )
    .unwrap();
    let report = seikika_model::validate_portal(dir.path()).unwrap();
    let said: Vec<_> = report
        .errors
        .iter()
        .map(|d| format!("{} {} {}", d.code, d.file, d.path))
        .collect();
    assert_eq!(
        said,
        ["xref.map-from seikika.yaml /kindExtensions/0/map/0/from"]
    );
}

#[test]
fn manifest_loading_preserves_runtime_references() {
    // Set both resolver inputs without changing the environment of concurrent tests.
    if std::env::var_os("SEIKIKA_LITERAL_TEST_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "manifest_loading_preserves_runtime_references"])
            .env("SEIKIKA_LITERAL_TEST_CHILD", "1")
            .env("GITHUB_APP_ID", "build-only-credential")
            .env(
                "SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY",
                "secret-only-credential",
            )
            .output() // Kept out of this suite's own list of results.
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        return;
    }
    let loaded = seikika_model::load::load(&reference()).unwrap();
    let (manifest, errors) = seikika_model::validate_manifest(&loaded.document, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let config = manifest.unwrap().connectors[0].config.clone().unwrap();
    assert_eq!(config["appId"], "${env:GITHUB_APP_ID}");
    assert_eq!(config["privateKey"], "${secret:github-app-private-key}");
}

#[test]
fn json_and_yaml_validate_as_the_same_reference_manifest() {
    let dir = scratch_copy();
    let path = dir.join("seikika.yaml");
    let yaml = seikika_model::load::load(&path).unwrap();
    let input: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let json = dir.join("seikika.json");
    std::fs::write(&json, serde_json::to_vec(&input).unwrap()).unwrap();
    let loaded = seikika_model::load::load(&json).unwrap();
    assert_eq!(loaded.declared(), yaml.declared());
    for source in [yaml, loaded] {
        let (manifest, errors) = seikika_model::validate_source(&source);
        assert!(manifest.is_some() && errors.is_empty(), "{errors:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
