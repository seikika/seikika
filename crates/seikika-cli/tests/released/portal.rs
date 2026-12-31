//! A small portal that uses every part of a baseline.

use serde_json::{Value, json};
use std::path::Path;
use std::process::Output;

pub fn stdout(o: &Output) -> String {
    let (out, err) = (&o.stdout, &o.stderr);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(err));
    String::from_utf8(out.clone()).unwrap()
}

pub const THINGS: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: things, package: builtin:git-files, runtime: remote, records: [thing], freshness: {thing: 1h}}
kinds:
  - name: Thing
    description: A thing with docs and tests.
    identityFrom: [connector:things]
    fields:
      tested: {type: boolean, description: Whether it has a test.}
      undocumented: {type: list, items: string, description: Its undocumented parts.}
    sources: {default: [connector:things]}
    map:
      - {from: things/thing, id: "'thing:' + record.name", set: "{'tested': record.tested, 'undocumented': record.undocumented}"}
scorecards:
  - name: quality
    kind: Thing
    owner: group:maintainers
    levels: [bronze, silver]
    ratchet: {newEntitiesAtLeast: bronze}
    rules:
      - {name: tested, level: bronze, check: "entity.tested", fix: "Add a test."}
      - {name: documented, level: silver, check: "entity.undocumented.size() == 0", evidence: "entity.undocumented", fix: "Document them."}
"#;

/// Everything else a baseline can hold: a rule with a measure, one with finding keys, a waived
/// failure, a scorecard whose floor keeps passing entities out, and a campaign.
pub const MORE: &str = r#"
  - name: size
    kind: Thing
    owner: group:maintainers
    levels: [small]
    ratchet: {newEntitiesAtLeast: small}
    rules:
      - {name: short, level: small, check: "entity.undocumented.size() < 2", measure: "entity.undocumented.size()", evidence: "entity.undocumented", fix: "Shorten it."}
  - name: findings
    kind: Thing
    owner: group:maintainers
    levels: [clean]
    rules:
      - {name: none-left, level: clean, check: "entity.undocumented.size() == 0", findingIdentity: true, evidence: "entity.undocumented.map(f, {'key': f, 'text': f + ' is undocumented'})", fix: "Document them."}
waivers:
  - {scorecard: size, entity: 'thing:a', rule: short, decision: D01MAV06R7TGJ01ZZ9BJKTCR2Y2, reason: Approved exception., expires: 2099-12-31}
campaigns:
  - name: tested
    owner: group:maintainers
    title: Every thing tested
    includes: [{scorecard: quality, rules: [tested]}]
  - name: shorter
    owner: group:maintainers
    title: Every thing short
    start: 2026-01-01
    includes: [{scorecard: size, rules: [short]}]
"#;

pub fn portal(dir: &Path, manifest: &str, things: &[(&str, Value, &[&str])]) {
    std::fs::create_dir_all(dir.join("fixtures")).unwrap();
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let lines: Vec<String> = things
        .iter()
        .map(|(name, tested, undocumented)| {
            json!({"type": "record", "kind": "thing", "externalId": format!("thing:{name}"),
                "data": {"name": name, "tested": tested, "undocumented": undocumented}})
            .to_string()
        })
        .collect();
    std::fs::write(dir.join("fixtures/things.ndjson"), lines.join("\n")).unwrap();
}
