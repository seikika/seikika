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
