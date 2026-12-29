//! A package proves its definitions in its own test portal, and a portal that includes it is
//! credited with that evidence for the definitions the test portal tested
//! (D01M99N8QYMHMHDV1N7H97AV9EZ). A parameter that changes a rule, or which entities its card
//! rates, changes what was tested, so the credit lapses.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

const PACKAGE: &str = r"
apiVersion: seikika.com/package/v0
name: sizes
version: 0.1.0
description: Rate things by size.
parameters:
  max: {type: integer, default: 3, description: The largest size that passes.}
  scope: {type: string, default: 'true', description: Which things the card rates.}
";

const FRAGMENT: &str = r#"
connectors:
  - {name: things, package: builtin:fixture, runtime: in-image, records: [thing]}
kinds:
  - name: Thing
    description: Something with a size.
    identityFrom: [connector:things]
    fields: {size: {type: integer, description: How big the thing is.}}
    sources: {default: [connector:things]}
    map: [{from: things/thing, id: "'thing:' + record.name", set: "{'size': record.size}"}]
scorecards:
  - name: small
    kind: Thing
    appliesTo: ${param:scope}
    owner: group:a
    levels: [bronze]
    rules:
      - {name: small-enough, level: bronze, check: "entity.size <= ${param:max}"}
"#;

const TEST_PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: sizes-test, owner: group:a, seikika: "0.1"}
include: [{package: ..}]
tests: [tests/sizes.yaml]
"#;

const TESTS: &str = r"
name: sizes
assert:
  - name: a small thing passes
    expect: score('small', 'thing:pebble').rules['small-enough'] == 'pass'
  - name: a big thing fails
    expect: score('small', 'thing:boulder').rules['small-enough'] == 'fail'
";

const FIXTURES: &str = r#"{"type":"record","kind":"thing","externalId":"thing:pebble","data":{"name":"pebble","size":1}}
{"type":"record","kind":"thing","externalId":"thing:boulder","data":{"name":"boulder","size":9}}
"#;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A package with a test portal, and a portal that includes it with `with`.
fn portal(dir: &Path, with: &str) -> std::path::PathBuf {
    let pkg = dir.join("sizes");
    write(&pkg.join("seikika-package.yaml"), PACKAGE);
    write(&pkg.join("fragments/sizes.yaml"), FRAGMENT);
    write(&pkg.join("tests/seikika.yaml"), TEST_PORTAL);
    write(&pkg.join("tests/tests/sizes.yaml"), TESTS);
    write(&pkg.join("tests/fixtures/things.ndjson"), FIXTURES);
    let root = dir.join("portal");
    write(
        &root.join("seikika.yaml"),
        &format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: adopter, owner: group:a, seikika: \"0.1\"}}\ninclude: [{{package: ../sizes{with}}}]\n"
        ),
    );
    root
}

fn describe(root: &Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["describe", "scorecards"])
        .arg(root)
        .output()
        .expect("run seikika");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn record<'a>(records: &'a [Value], kind: &str) -> &'a Value {
    &records
        .iter()
        .find(|r| r["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} record"))["data"]
}

#[test]
fn an_included_package_is_credited_with_its_own_tests() {
    let dir = tempfile::tempdir().unwrap();
    let records = describe(&portal(dir.path(), ""));
    assert_eq!(record(&records, "connector")["fixtureRecords"], 2);
    assert_eq!(
        record(&records, "connector")["withoutFixtures"],
        serde_json::json!([])
    );
    let rule = record(&records, "rule");
    assert_eq!(rule["tested"], true, "{rule}");
    assert_eq!(rule["testedOutcomes"], serde_json::json!(["fail", "pass"]));
    assert_eq!(rule["fixture"]["pass"], 1);
    assert_eq!(rule["fixture"]["fail"], 1);
    let card = record(&records, "scorecard");
    assert_eq!(card["tested"], true, "{card}");
    let kind = record(&records, "kind");
    assert_eq!(kind["tested"], true, "{kind}");
    assert_eq!(kind["fixtureEntities"], 2);
    let field = record(&records, "field");
    assert_eq!(field["fixture"]["withValue"], 2, "{field}");
}

#[test]
fn a_parameter_that_changes_a_rule_loses_the_credit() {
    let dir = tempfile::tempdir().unwrap();
    let records = describe(&portal(dir.path(), ", with: {max: 5}"));
    let rule = record(&records, "rule");
    assert_eq!(rule["tested"], false, "{rule}");
    assert_eq!(rule["fixture"]["pass"], 0);
    assert_eq!(record(&records, "scorecard")["tested"], false);
    // The kind didn't change, so its evidence still holds.
    assert_eq!(record(&records, "kind")["tested"], true);
}

#[test]
fn a_parameter_that_changes_what_a_card_rates_loses_the_credit() {
    let dir = tempfile::tempdir().unwrap();
    let records = describe(&portal(dir.path(), ", with: {scope: 'entity.size > 2'}"));
    // The rule is the same, but the card it was tested on rated other things.
    let rule = record(&records, "rule");
    assert_eq!(rule["tested"], false, "{rule}");
    assert_eq!(record(&records, "scorecard")["tested"], false);
    assert_eq!(record(&records, "kind")["tested"], true);
}

fn alternate(dir: &Path) -> std::path::PathBuf {
    portal(dir, "");
    let root = dir.join("sizes/tests");
    write(
        &root.join("seikika.yaml"),
        &TEST_PORTAL.replace("sizes.yaml]", "sizes.yaml, tests/other.yaml]"),
    );
    write(
        &root.join("tests/other.yaml"),
        r#"name: changed size
fixtureSet: other
assert:
  - name: same key now fails
    expect: score('small', 'thing:pebble').rules['small-enough'] == 'fail'
  - name: the alternate inventory reaches none
    expect: score('small', 'thing:pebble').level == 'none'
"#,
    );
    write(
        &root.join("fixture-sets/other/fixtures/things.ndjson"),
        &FIXTURES
            .lines()
            .find(|l| l.contains("boulder"))
            .unwrap()
            .replace("boulder", "pebble"),
    );
    root
}

#[test]
fn independent_suites_reuse_ids_and_count_each_subject_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = alternate(dir.path());
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("test")
        .arg(&root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let results: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(results["results"][2]["suite"], "[other] changed size");
    for path in [&root, &dir.path().join("portal")] {
        let records = describe(path);
        assert_eq!(record(&records, "rule")["fixture"]["fail"], 2);
        assert_eq!(record(&records, "scorecard")["fixtureLevels"]["none"], 2);
        assert_eq!(record(&records, "kind")["fixtureEntities"], 2);
    }
    // Removing the named input must not recover the default pebble.
    write(&root.join("fixture-sets/other/fixtures/things.ndjson"), "");
    write(
        &root.join("tests/other.yaml"),
        &format!("fixtureSet: other\n{TESTS}"),
    );
    let failed = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("test")
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stdout).contains("no entity thing:pebble"));
    assert_eq!(record(&describe(&root), "rule")["fixture"]["fail"], 1);
}

#[test]
fn a_broken_named_suite_cannot_supply_package_credit() {
    let dir = tempfile::tempdir().unwrap();
    let root = alternate(dir.path());
    let file = root.join("tests/other.yaml");
    let suite = std::fs::read_to_string(&file).unwrap();
    write(
        &file,
        &format!("{suite}\n  - {{name: broken, expect: 'false'}}\n"),
    );
    assert_eq!(
        record(&describe(&dir.path().join("portal")), "rule")["fixture"]["fail"],
        1
    );
}

fn mutations(path: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("test")
        .arg(path)
        .args(["--mutations", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["mutations"].take()
}

#[test]
fn matching_packages_prove_only_the_edits_their_own_suites_kill() {
    let dir = tempfile::tempdir().unwrap();
    let suite = alternate(dir.path());
    let root = dir.path().join("portal");
    let initial = mutations(&root);
    assert_eq!(initial[0]["status"], "killed");
    assert_eq!(initial[0]["portal"]["status"], "untested");
    assert_eq!(initial[0]["package"]["name"], "sizes");
    assert_eq!(initial[1]["status"], "survived");
    assert_eq!(mutations(&suite)[0]["package"], Value::Null);
    write(
        &suite.join("fixture-sets/other/fixtures/things.ndjson"),
        &FIXTURES
            .lines()
            .next()
            .unwrap()
            .replace("\"size\":1", "\"size\":3"),
    );
    let file = suite.join("tests/other.yaml");
    let tests = std::fs::read_to_string(&file)
        .unwrap()
        .replace("== 'fail'", "== 'pass'")
        .replace("== 'none'", "== 'bronze'");
    write(&file, &tests);
    let updated = mutations(&root);
    assert_eq!(updated[1]["package"]["status"], "killed");
    assert!(
        updated[1]["witness"]
            .as_str()
            .unwrap()
            .starts_with("sizes / tests/other.yaml")
    );
    write(
        &file,
        &format!("{tests}\n  - {{name: broken, expect: 'false'}}\n"),
    );
    assert_eq!(mutations(&root)[0]["status"], "untested");
}

#[test]
fn mutations_do_not_cross_threshold_or_scope_overrides() {
    for parameter in [", with: {max: 2}", ", with: {scope: 'entity.size > 2'}"] {
        let dir = tempfile::tempdir().unwrap();
        let edits = mutations(&portal(dir.path(), parameter));
        assert_eq!(edits.as_array().unwrap().len(), 2);
        assert!(
            edits
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["package"].is_null() && e["status"] == "untested")
        );
    }
}

#[test]
fn renamed_cards_require_the_same_installed_fragment() {
    let dir = tempfile::tempdir().unwrap();
    let root = portal(dir.path(), ", with: {label: consumer}");
    let pkg = dir.path().join("sizes");
    write(
        &pkg.join("seikika-package.yaml"),
        &format!(
            "{PACKAGE}  label: {{type: string, default: small, description: Scorecard name.}}\n"
        ),
    );
    let fragment = FRAGMENT.replace("name: small\n", "name: ${param:label}\n");
    write(&pkg.join("fragments/sizes.yaml"), &fragment);
    let edits = mutations(&root);
    assert_eq!(edits[0]["scorecard"], "consumer");
    assert_eq!(edits[0]["package"]["scorecard"], "small");
    assert_eq!(edits[0]["status"], "killed");

    // A test portal pointing at a different copy is not this package's evidence.
    let copy = dir.path().join("copy");
    write(&copy.join("seikika-package.yaml"), PACKAGE);
    write(&copy.join("fragments/sizes.yaml"), FRAGMENT);
    write(
        &pkg.join("tests/seikika.yaml"),
        &TEST_PORTAL.replace("package: ..", "package: ../../copy"),
    );
    assert_eq!(mutations(&root)[0]["package"], Value::Null);
}
