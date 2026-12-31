//! `seikika describe scorecards` reports the facts the meta scorecards judge. These cases are the
//! cheapest ways to game them (docs/design/meta-standards-review.md): a map that reads nothing, and
//! rubric guidance that is blank or says nothing about failing.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

const MANIFEST: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: things, package: builtin:git-files, runtime: remote, records: [thing, extra], freshness: {thing: 1h, extra: 1h}}
kinds:
  - name: Thing
    description: A thing.
    identityFrom: [connector:things]
    fields:
      title: {type: string, description: Its name.}
      hash: {type: string, description: Version of the thing.}
    sources: {default: [connector:things]}
    map:
      - {from: things/thing, id: "'thing:' + record.name", set: "{'title': record.name, 'hash': record.hash}"}
      - {from: things/extra, id: "'thing:x'", set: "{}"}
rubrics:
  - name: blank
    kind: Thing
    description: Judges a thing.
    criteria:
      - {name: empty, question: Is it useful?, guidance: ""}
      - {name: restated, question: Is it good?, guidance: Is the thing good enough overall?}
      - {name: real, question: Is it named?, guidance: Fail when the thing has no title at all in its file.}
"#;

fn describe(dir: &std::path::Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["describe", "scorecards"])
        .arg(dir)
        .output()
        .expect("run seikika");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
fn a_map_that_reads_nothing_and_guidance_that_says_nothing_are_reported() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("seikika-describe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("seikika.yaml"), MANIFEST).unwrap();
    let records = describe(&dir);
    let of = |kind: &str| -> Value {
        records
            .iter()
            .find(|r| r["kind"] == kind)
            .map(|r| r["data"].clone())
            .unwrap_or_else(|| panic!("no {kind} record"))
    };
    assert_eq!(of("connector")["unmapped"], serde_json::json!(["extra"]));
    assert_eq!(
        of("rubric")["unguided"],
        serde_json::json!(["empty", "restated"])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `seikika describe reserved-kinds` is what the docs site builds its reference page from.
#[test]
fn reserved_kinds_are_records_the_docs_site_can_render() {
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(["describe", "reserved-kinds"])
        .output()
        .expect("run seikika");
    assert!(out.status.success());
    let records: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let names: Vec<&str> = seikika_model::reserved::names().collect();
    assert_eq!(records.len(), names.len());
    for (record, name) in records.iter().zip(names) {
        assert_eq!(record["kind"], "reserved-kind");
        assert_eq!(record["data"]["name"], name);
        for key in ["description", "id", "question", "source", "fedBy"] {
            assert!(
                !record["data"][key].as_str().unwrap().is_empty(),
                "{name}.{key}"
            );
        }
        assert!(
            !record["data"]["fields"].as_object().unwrap().is_empty(),
            "{name}"
        );
    }
}

/// `released/commands-v0.20.0.json` lists each command of the published 0.20.0 program with its
/// flags and positional arguments. Scripts and CI jobs name them, so each must still exist.
#[test]
fn every_command_and_flag_of_0_20_0_still_exists() {
    type Commands = std::collections::BTreeMap<String, Vec<String>>;
    let released: Commands =
        serde_json::from_str(include_str!("released/commands-v0.20.0.json")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("describe")
        .output()
        .unwrap();
    assert!(output.status.success());
    let current: Commands = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter_map(|record| {
            let name = record["externalId"]
                .as_str()?
                .strip_prefix("cli:")?
                .to_owned();
            let args = record["data"]["args"].as_array()?;
            let args = args.iter().map(|arg| match arg["long"].as_str() {
                Some(long) => format!("--{long}"),
                None => format!("<{}>", arg["name"].as_str().unwrap()),
            });
            Some((name, args.collect()))
        })
        .collect();
    let mut gone = Vec::new();
    for (command, args) in &released {
        match current.get(command) {
            None => gone.push(command.clone()),
            Some(now) => gone.extend(
                args.iter()
                    .filter(|arg| !now.contains(arg))
                    .map(|arg| format!("{command} {arg}")),
            ),
        }
    }
    assert!(released.len() > 60, "{}", released.len());
    assert!(gone.is_empty(), "{gone:#?}");
}

/// Scripts branch on these: 0 when the answer is yes, 1 when a check says no, 2 when there is no
/// answer because the command could not run.
#[test]
fn exit_status_tells_a_failed_check_from_a_command_that_could_not_run() {
    let dir = tempfile::tempdir().unwrap();
    let status = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap()
            .status
            .code()
    };
    let write = |text: &str| std::fs::write(dir.path().join("seikika.yaml"), text).unwrap();
    assert_eq!(status(&["validate"]), Some(2), "no manifest");
    assert_eq!(status(&["validate", "--nonsense"]), Some(2), "unknown flag");
    write("apiVersion: seikika.com/v1alpha1\nportal: {name: demo}\n");
    assert_eq!(status(&["validate"]), Some(1), "an invalid manifest");
    write(
        "apiVersion: seikika.com/v1alpha1\nportal: {name: demo, owner: 'group:a', seikika: '0.20'}\n",
    );
    assert_eq!(status(&["validate"]), Some(0), "a valid manifest");
}
