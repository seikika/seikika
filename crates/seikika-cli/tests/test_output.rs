//! `seikika test` output points at what to edit (#314): a failing expectation names its test
//! file, a missing score says why, and a failing computed field names the file that declares it.
//! The computed field reads `linePercent`, which is declared but no record sets, so it fails when
//! evaluated; reading an undeclared field is rejected earlier, by `seikika validate` (`cel.field`).

use std::path::Path;
use std::process::Command;

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

const MANIFEST: &str = r#"apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
include: [standards/coverage.yaml]
connectors:
  - {name: things, package: builtin:workspace, runtime: in-image, records: [thing, widget]}
kinds:
  - name: Widget
    identityFrom: [connector:things]
    fields: {name: {type: string}}
    sources: {default: [connector:things]}
    map: [{from: things/widget, id: "'widget:' + record.name", set: "{'name': record.name}"}]
tests: [tests/coverage.test.yaml]
"#;

const STANDARD: &str = r#"kinds:
  - name: Thing
    identityFrom: [connector:things]
    fields:
      name: {type: string}
      linePercent: {type: number}
      covered: {type: boolean, computed: "entity.linePercent >= 80"}
    sources: {default: [connector:things]}
    map: [{from: things/thing, id: "'thing:' + record.name", set: "{'name': record.name}"}]
scorecards:
  - name: coverage
    kind: Thing
    owner: group:maintainers
    levels: [bronze]
    rules:
      - {name: covered, level: bronze, check: "entity.covered == true", fix: "Add tests until line coverage reaches 80 percent."}
"#;

const TESTS: &str = r#"name: coverage
assert:
  - name: an unknown entity
    expect: score('coverage', 'thing:b').level == 'bronze'
  - name: another kind
    expect: score('coverage', 'widget:w').level == 'bronze'
  - name: a misspelt scorecard
    expect: score('covrage', 'thing:a').level == 'bronze'
"#;

#[test]
fn test_failures_name_the_file_and_the_reason() {
    let root = std::env::temp_dir().join(format!("seikika-test-output-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "seikika.yaml", MANIFEST);
    write(&root, "standards/coverage.yaml", STANDARD);
    write(&root, "tests/coverage.test.yaml", TESTS);
    write(
        &root,
        "fixtures/things.ndjson",
        "{\"type\":\"record\",\"kind\":\"thing\",\"externalId\":\"thing:a\",\"data\":{\"name\":\"a\"}}\n{\"type\":\"record\",\"kind\":\"widget\",\"externalId\":\"widget:w\",\"data\":{\"name\":\"w\"}}\n",
    );
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["test", root.to_str().unwrap()])
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(!o.status.success());
    for expected in [
        "WARN  thing:a.covered: No such key: linePercent (Thing.covered in standards/coverage.yaml) [computed.error]",
        "no score coverage for thing:b: there is no entity thing:b)  [tests/coverage.test.yaml]",
        "no score coverage for widget:w: coverage scores Thing entities and widget:w is a Widget)  [tests/coverage.test.yaml]",
        "no score covrage for thing:a: no scorecard covrage scores any entity",
    ] {
        assert!(out.contains(expected), "missing {expected:?} in\n{out}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

fn mutation_portal() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "seikika.yaml",
        &MANIFEST.replace(
            "coverage.test.yaml]",
            "coverage.test.yaml, tests/edge.test.yaml]",
        ),
    );
    write(
        root,
        "standards/coverage.yaml",
        &STANDARD
            .replace("entity.covered == true", "entity.name.size() >= 2")
            .replace("fix:", "evidence: \"[entity.name]\", fix:"),
    );
    for (folder, name) in [("fixtures", "long"), ("fixture-sets/edge/fixtures", "ab")] {
        write(
            root,
            &format!("{folder}/things.ndjson"),
            &format!(
                r#"{{"type":"record","kind":"thing","externalId":"thing:one","data":{{"name":"{name}"}}}}"#
            ),
        );
    }
    write(
        root,
        "tests/coverage.test.yaml",
        "name: ordinary\nassert:\n  - name: long\n    expect: score('coverage', 'thing:long').level == 'bronze'\n",
    );
    write(
        root,
        "tests/edge.test.yaml",
        "name: edge\nfixtureSet: edge\nassert:\n  - name: at two\n    expect: score('coverage', 'thing:ab').rules['covered'] == 'pass'\n",
    );
    dir
}

fn replay(root: &Path, success: bool) -> serde_json::Value {
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("test")
        .arg(root)
        .args(["--mutations", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(
        o.status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn mutations_use_independent_sets_and_replay_deterministically() {
    let dir = mutation_portal();
    let root = dir.path();
    let report = replay(root, true);
    assert_eq!(report, replay(root, true));
    let edits = report["mutations"].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0]["id"], "invert@root");
    assert_eq!(edits[1]["id"], "edge@root");
    assert_eq!(edits[1]["status"], "killed");
    assert_eq!(edits[1]["witness"], "tests/edge.test.yaml / at two");
    write(
        root,
        "tests/edge.test.yaml",
        "name: edge\nfixtureSet: edge\nassert:\n  - name: only entity\n    expect: entity('thing:ab').name == 'ab'\n",
    );
    assert_eq!(replay(root, true)["mutations"][1]["status"], "survived");
    write(root, "tests/coverage.test.yaml", TESTS);
    let red = replay(root, false);
    assert_eq!(red["failed"], 3);
    assert_eq!(red["mutations"], serde_json::Value::Null);
}

#[test]
fn losing_an_evidence_key_is_not_a_kill() {
    let dir = mutation_portal();
    let root = dir.path();
    write(
        root,
        "tests/coverage.test.yaml",
        "name: other\nassert: []\n",
    );
    assert_eq!(replay(root, true)["mutations"][0]["status"], "killed");
    write(
        root,
        "tests/edge.test.yaml",
        "name: edge\nfixtureSet: edge\nassert:\n  - name: only entity\n    expect: entity('thing:ab').name == 'ab'\n",
    );
    assert_eq!(replay(root, true)["mutations"][0]["status"], "untested");
    write(
        root,
        "fixtures/things.ndjson",
        r#"{"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a"}}"#,
    );
    write(
        root,
        "tests/coverage.test.yaml",
        "name: evidence\nassert:\n  - name: missing key\n    expect: score('coverage','thing:a').evidence['covered'] == ['a']\n",
    );
    let result = replay(root, true);
    assert_eq!(result["mutations"][0]["status"], "error");
    assert_eq!(result["mutations"][1]["status"], "survived");
}

#[test]
fn a_portal_without_tests_says_so_and_empty_test_files_fail() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "seikika.yaml",
        &MANIFEST.replace("tests: [tests/coverage.test.yaml]\n", ""),
    );
    write(root.path(), "standards/coverage.yaml", STANDARD);
    let run = || {
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["test", root.path().to_str().unwrap()])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        (o.status.code(), said)
    };
    let (code, said) = run();
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("no tests: list test files"), "{said}");

    write(root.path(), "seikika.yaml", MANIFEST);
    write(
        root.path(),
        "tests/coverage.test.yaml",
        "name: coverage\nassert: []\n",
    );
    let (code, said) = run();
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("hold no test"), "{said}");
}

const REFERENCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/reference-portal"
);

fn reference_command(action: &str) -> Command {
    let bin =
        std::env::var_os("SEIKIKA_BIN").unwrap_or_else(|| env!("CARGO_BIN_EXE_seikika").into());
    let mut command = Command::new(bin);
    command.arg(action).arg(REFERENCE);
    command
}

fn successful_stdout(command: &mut Command) -> Vec<u8> {
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(
        output.status.success(),
        "{command:?} failed ({}):\n{}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    output.stdout
}

#[test]
fn reference_portal_reports_tests_and_authorization_cases() {
    // The reference task and workspace CI require OpenFGA. Local cargo test may lack it.
    if std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none()
        && Command::new(seikika_authz::openfga::binary())
            .arg("version")
            .output()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    {
        eprintln!("skipping authorization check: set SEIKIKA_OPENFGA_BIN");
        return;
    }
    let stdout = successful_stdout(reference_command("test").args(["--format", "json"]));
    let report: serde_json::Value =
        serde_json::from_slice(&stdout).expect("seikika test JSON report");
    assert_eq!(report["failed"], 0, "expected zero failures");
    for field in ["authz_tests", "results"] {
        assert!(
            report[field]
                .as_array()
                .is_some_and(|items| !items.is_empty()),
            "expected a nonempty {field} array in the test report"
        );
    }
}

#[test]
fn reference_portal_validates_and_reproduces_expected_files() {
    successful_stdout(&mut reference_command("validate"));
    let out = tempfile::tempdir().unwrap();
    successful_stdout(reference_command("derive").arg("--out").arg(out.path()));
    for name in [
        "expected/entities.json",
        "expected/scorecards.json",
        "expected/options.json",
        "expected/orphans.json",
        "authz/tuples.expected.json",
    ] {
        let actual = std::fs::read(out.path().join(name))
            .unwrap_or_else(|e| panic!("cannot read derived {name}: {e}"));
        let expected = std::fs::read(Path::new(REFERENCE).join(name))
            .unwrap_or_else(|e| panic!("cannot read committed {name}: {e}"));
        assert!(
            actual == expected,
            "seikika derive did not reproduce {name}"
        );
    }
}
