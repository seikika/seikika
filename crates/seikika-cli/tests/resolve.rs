//! `seikika resolve` and preflight's `resolution` block through the public CLI, on a small
//! checkout outside git: the portal's directory is the checkout.
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: langs, owner: group:owners, seikika: '>=0.1'}
kinds:
  - name: Crate
    identityFrom: [native]
    sources: {default: [native]}
    fields: {name: {type: string}}
scorecards:
  - name: crate-health
    kind: Crate
    owner: group:owners
    levels: [bronze]
    rules:
      - {name: named, level: bronze, check: "entity.name != ''"}
languages:
  units:
    attach:
      cargo: {kind: Crate, id: "crate:{name}"}
  profiles:
    Rust:
      tools:
        - {tool: rustfmt, role: formatter, mode: file}
        - {tool: clippy, role: linter, mode: unit}
      standards: {viaUnit: [crate-health]}
      skill: edit-rust
"#;

fn checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("seikika.yaml", MANIFEST),
        (
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        ),
        ("src/lib.rs", "pub fn demo() {}\n"),
        ("README.md", "# Demo\n"),
    ] {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    dir
}

fn seikika(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(root)
        .env("SEIKIKA_CONNECTORS_DIR", root)
        .args(args)
        .output()
        .unwrap()
}

fn json(output: &Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn resolve_names_the_language_units_and_checks_of_each_path() {
    let dir = checkout();
    let out = json(&seikika(
        dir.path(),
        &["resolve", "src/lib.rs", "src/new.rs", "--portal", "."],
    ));
    assert_eq!(out["format"], "seikika-resolution/v1");
    let paths = out["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 2);
    let lib = &paths[0];
    assert_eq!(lib["path"], "src/lib.rs");
    assert_eq!(lib["language"], "Rust");
    assert_eq!(lib["id"], "language:rust");
    assert_eq!(lib["status"], "profiled");
    assert_eq!(lib["units"][0]["id"], "unit:cargo/.");
    assert_eq!(lib["units"][0]["subject"], "crate:demo");
    assert_eq!(lib["checks"][0]["tool"], "rustfmt");
    assert_eq!(lib["checks"][0]["measured"], "now");
    assert_eq!(lib["checks"][1]["measured"], "last run");
    assert_eq!(lib["standards"][0]["scorecard"], "crate-health");
    assert_eq!(lib["skill"], "edit-rust");
    assert_eq!(paths[1]["exists"], false);
    assert_eq!(paths[1]["language"], "Rust");
}

#[test]
fn resolve_without_a_portal_still_finds_language_and_units() {
    let dir = checkout();
    let out = json(&seikika(
        dir.path(),
        &["resolve", "src/lib.rs", "--portal", "missing"],
    ));
    let lib = &out["paths"][0];
    assert_eq!(lib["language"], "Rust");
    assert_eq!(lib["status"], "unprofiled");
    assert_eq!(lib["units"][0]["id"], "unit:cargo/.");
    assert!(lib["checks"].as_array().unwrap().is_empty());
}

#[test]
fn resolve_refuses_a_directory_or_a_path_outside_the_checkout() {
    let dir = checkout();
    let out = seikika(dir.path(), &["resolve", "src", "--portal", "."]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("give a file"),
        "{out:?}"
    );
    let out = seikika(dir.path(), &["resolve", "../elsewhere.rs", "--portal", "."]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("outside the checkout"),
        "{out:?}"
    );
}

#[test]
fn records_are_the_language_and_unit_records_the_core_connector_sends() {
    let dir = checkout();
    let out = seikika(dir.path(), &["resolve", "--records", "--portal", "."]);
    assert!(out.status.success(), "{out:?}");
    let records: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(records.iter().all(|r| r["type"] == "record"));
    let find = |id: &str| {
        records
            .iter()
            .find(|r| r["externalId"] == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let rust = find("language:rust");
    assert_eq!(rust["kind"], "language");
    assert_eq!(rust["data"]["slug"], "rust");
    assert_eq!(rust["data"]["profiled"], true);
    let unit = find("unit:cargo/.");
    assert_eq!(unit["kind"], "unit");
    assert_eq!(unit["data"]["subject"], "crate:demo");
    assert_eq!(unit["data"]["primaryLanguage"], "language:rust");
    find("unit:repository/.");
    find("language:markdown");
}

#[test]
fn a_language_ratchet_requires_configured_and_collected_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let manifest = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: langs, owner: group:owners, seikika: '>=0.1'}
scorecards:
  - name: language-coverage
    kind: Language
    owner: group:owners
    levels: [bronze]
    ratchet: {advisory: false, newEntitiesAtLeast: bronze}
    rules:
      - {name: covered, level: bronze, check: "entity.filesWithoutStandards == 0"}
"#;
    let file = root.join("seikika.yaml");
    fs::write(&file, manifest).unwrap();
    let invalid = seikika(root, &["validate", "."]);
    assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
    assert!(String::from_utf8_lossy(&invalid.stdout).contains("languages.inventory"));

    fs::write(&file, manifest.replace("advisory: false", "advisory: true")).unwrap();
    let advisory = seikika(root, &["validate", "."]);
    assert!(advisory.status.success(), "{advisory:?}");

    fs::write(&file, format!("{manifest}languages: {{}}\n")).unwrap();
    let baseline = root.join("results.json");
    let gate = ["report", ".", "--baseline", "results.json", "--update"];
    let skipped = seikika(
        root,
        &[
            &gate[..],
            &["--skip", "seikika,seikika-assessments,seikika-languages"],
        ]
        .concat(),
    );
    assert_eq!(skipped.status.code(), Some(2), "{skipped:?}");
    assert!(String::from_utf8_lossy(&skipped.stderr).contains("language inventory is required"));
    assert!(!baseline.exists());

    // A checkout without programming files can still establish a baseline.
    let records = seikika(root, &["resolve", "--records", "--portal", "."]);
    assert!(records.status.success(), "{records:?}");
    fs::create_dir(root.join("fixtures")).unwrap();
    fs::write(
        root.join("fixtures/seikika-languages.ndjson"),
        records.stdout,
    )
    .unwrap();
    let scanned = seikika(root, &[&gate[..], &["--fixtures"]].concat());
    assert!(scanned.status.success(), "{scanned:?}");
    assert!(baseline.exists());
}

#[test]
fn resolution_rejects_missing_and_non_directory_checkout_roots() {
    let dir = checkout();
    let root = dir.path();
    for invalid in ["missing", "README.md"] {
        let manifest =
            MANIFEST.replace("languages:\n", &format!("languages:\n  root: {invalid}\n"));
        fs::write(root.join("seikika.yaml"), manifest).unwrap();
        for subject in ["--records", "src/lib.rs"] {
            let out = seikika(root, &["resolve", subject, "--portal", "."]);
            assert_eq!(out.status.code(), Some(2), "{out:?}");
            assert!(String::from_utf8_lossy(&out.stderr).contains("check languages.root"));
        }
    }
}

#[test]
fn preflight_starts_with_the_resolution_and_reaches_the_unit_subject() {
    let dir = checkout();
    let out = json(&seikika(
        dir.path(),
        &["skills", "preflight", "src/lib.rs", "--portal", "."],
    ));
    let r = &out["resolution"];
    assert_eq!(r["language"], "Rust");
    assert_eq!(r["units"][0]["subject"], "crate:demo");
    let rows = out["scorecards"].as_array().unwrap();
    let health = rows
        .iter()
        .find(|row| row["name"] == "crate-health")
        .unwrap_or_else(|| panic!("no crate-health row in {rows:?}"));
    assert_eq!(health["entity"], "crate:demo");
    assert_eq!(health["via"], "unit unit:cargo/.");
    // The resolution is computed in process; preflight doesn't run the whole-checkout resolver.
    let collected = out["collectedConnectors"].as_array().unwrap();
    assert!(
        collected.iter().all(|c| c != "seikika-languages"),
        "{collected:?}"
    );
}

#[test]
fn outside_git_a_seikika_portal_resolves_the_directory_it_sits_in() {
    let dir = checkout();
    fs::create_dir(dir.path().join(".seikika")).unwrap();
    fs::rename(
        dir.path().join("seikika.yaml"),
        dir.path().join(".seikika/seikika.yaml"),
    )
    .unwrap();
    let out = json(&seikika(
        dir.path(),
        &["skills", "preflight", "src/lib.rs", "--portal", ".seikika"],
    ));
    assert_eq!(out["resolution"]["language"], "Rust");
    let resolved = json(&seikika(
        dir.path(),
        &["resolve", "src/lib.rs", "--portal", ".seikika"],
    ));
    assert_eq!(resolved["paths"][0]["units"][0]["subject"], "crate:demo");
}

#[test]
fn preflight_reports_a_path_resolution_cannot_place_instead_of_failing() {
    let dir = checkout();
    let portal = dir.path().join("portal");
    fs::create_dir(&portal).unwrap();
    fs::rename(dir.path().join("seikika.yaml"), portal.join("seikika.yaml")).unwrap();
    // Outside git, a portal directory not named .seikika is its own checkout, so src/lib.rs
    // lies outside it: preflight still answers and says why there is no resolution.
    let out = json(&seikika(
        dir.path(),
        &["skills", "preflight", "src/lib.rs", "--portal", "portal"],
    ));
    let error = out["resolution"]["error"].as_str().unwrap();
    assert!(error.contains("outside the checkout"), "{error}");
}

#[test]
fn component_preflight_and_inventory_use_imported_policy_and_inherited_attributes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let git = Command::new("git")
        .current_dir(root)
        .args(["init", "-q"])
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");
    for (path, text) in [
        (
            ".gitattributes",
            "products/leaf/*.asset linguist-language=Python\nproducts/leaf/generated.py linguist-generated\n",
        ),
        (
            "products/leaf/.gitattributes",
            "local.asset linguist-language=Go\n",
        ),
        ("products/leaf/input.asset", "print(1)\n"),
        ("products/leaf/local.asset", "package local\n"),
        ("products/leaf/generated.py", "print(0)\n"),
        (
            "products/sibling/index.js",
            "export const sibling = true;\n",
        ),
        (
            "shared/seikika-package.yaml",
            r"
apiVersion: seikika.com/package/v0
name: shared-language-standards
version: 1.0.0
fragments: [python.yaml]
",
        ),
        (
            "shared/python.yaml",
            r"
languages:
  profiles:
    Python:
      standards: {viaLanguage: [shared-python]}
scorecards:
  - name: shared-python
    kind: Language
    owner: group:owners
    levels: [bronze]
    rules:
      - {name: profiled, level: bronze, check: entity.profiled}
",
        ),
        (
            "products/leaf/.seikika/seikika.yaml",
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: leaf, owner: group:owners, seikika: '0.9'}
include: [{package: ../../../shared}]
languages:
  root: ..
  profiles:
    Python:
      dialects:
        input:
          paths: [input.asset]
          tools: [{tool: ruff, role: linter, mode: file}]
",
        ),
    ] {
        let full = root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    let portal = "products/leaf/.seikika";
    let preflight = json(&seikika(
        root,
        &[
            "skills",
            "preflight",
            "products/leaf/input.asset",
            "--portal",
            portal,
        ],
    ));
    let resolved = &preflight["resolution"];
    assert_eq!(resolved["language"], "Python");
    assert_eq!(resolved["dialects"], serde_json::json!(["input"]));
    assert_eq!(resolved["standards"][0]["scorecard"], "shared-python");
    assert!(
        preflight["scorecards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "shared-python" && row["entity"] == "language:python")
    );

    let output = seikika(root, &["resolve", "--records", "--portal", portal]);
    assert!(output.status.success(), "{output:?}");
    let records: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let find = |id: &str| records.iter().find(|record| record["externalId"] == id);
    let python = &find("language:python").unwrap()["data"];
    assert_eq!(python["standardScopeFiles"], 1);
    assert_eq!(python["filesWithoutStandards"], 0);
    assert_eq!(python["generatedFiles"], 1);
    assert_eq!(
        find("language:go").unwrap()["data"]["filesWithoutStandards"],
        1
    );
    assert!(find("language:javascript").is_none());
}
