//! What an earlier release accepted or wrote, against this build (docs/design/public-contracts.md).
//! Scripts name the commands, and repositories keep the baselines and assessments, so a new release
//! has to work with the ones it finds.
//!
//! `released/commands.json` is the last release's `commands.json`. `scripts/version-packages.sh`
//! copies it at each release. The other files under `released/` were written by the published
//! program that their name gives. Never write them again with a newer one.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Output};

fn seikika(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent") // dev mode, no authorization
        .output()
        .expect("seikika runs")
}

fn stdout(o: &Output) -> String {
    let (out, err) = (&o.stdout, &o.stderr);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(err));
    String::from_utf8(out.clone()).unwrap()
}

/// What a script can write after a command: its flags and arguments, by how the help spells them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Usage {
    /// Flags and arguments that a caller has to give.
    required: BTreeSet<String>,
    args: BTreeMap<String, Arg>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Arg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    short: Option<String>,
    /// False for a switch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    takes_value: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    values: BTreeSet<String>,
}

type Commands = BTreeMap<String, Usage>;

/// Reads `seikika COMMAND -h`.
fn usage(help: &str) -> Usage {
    let mut out = Usage::default();
    let line = help.lines().find(|l| l.starts_with("Usage: ")).unwrap();
    let words: Vec<&str> = line.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let of_a_flag = i > 0 && words[i - 1].starts_with("--");
        if word.starts_with("--") || (word.starts_with('<') && !of_a_flag) {
            out.required.insert((*word).to_owned());
        }
    }
    let mut last = None;
    for line in help.lines().skip_while(|l| !l.starts_with("Usage: ")) {
        let text = line.trim_start();
        // An option starts at most six columns in. Its text can follow on deeper lines.
        let starts = line.len() - text.len() <= 6 && line.starts_with(' ');
        if starts && (text.starts_with('-') || text.starts_with('<') || text.starts_with('[')) {
            let head = text.split("  ").next().unwrap();
            let long = head.split_whitespace().find(|w| w.starts_with("--"));
            let name = long.unwrap_or(head).trim_matches(['[', ']', '<', '>', '.']);
            let arg = Arg {
                short: long
                    .and(head.split_once(", "))
                    .map(|(short, _)| short.to_owned()),
                takes_value: long.is_some() && head.contains(['<', '[']),
                ..Arg::default()
            };
            out.args.insert(name.to_owned(), arg);
            last = Some(name.to_owned());
        }
        let Some(arg) = last.as_ref().and_then(|name| out.args.get_mut(name)) else {
            continue;
        };
        let noted = |label: &str| {
            let (_, rest) = line.split_once(label)?;
            Some(rest.split_once(']')?.0.to_owned())
        };
        if let Some(default) = noted("[default: ") {
            arg.default = Some(default);
        }
        if let Some(values) = noted("[possible values: ") {
            arg.values = values.split(", ").map(str::to_owned).collect();
        }
    }
    out
}

fn commands_of(program: &str) -> Commands {
    let run = |args: &[&str]| stdout(&Command::new(program).args(args).output().unwrap());
    run(&["describe"])
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|r| {
            r["externalId"]
                .as_str()
                .is_some_and(|id| id.starts_with("cli:"))
        })
        .map(|r| {
            let name = r["data"]["name"].as_str().unwrap().to_owned();
            let mut args: Vec<&str> = name.split(' ').collect();
            args.push("-h");
            let usage = usage(&run(&args));
            (name, usage)
        })
        .collect()
}

/// What a script written for `old` can no longer rely on.
fn gone(old: &Commands, new: &Commands) -> Vec<String> {
    let mut out = Vec::new();
    for (command, was) in old {
        let Some(now) = new.get(command) else {
            out.push(format!("{command}: gone"));
            continue;
        };
        for name in now.required.difference(&was.required) {
            out.push(format!("{command} {name}: now required"));
        }
        let old_required = &was.required;
        for (name, was) in &was.args {
            let mut found = |what: String| out.push(format!("{command} {name}: {what}"));
            let Some(now) = now.args.get(name) else {
                found("gone".into());
                continue;
            };
            if was.short.is_some() && now.short != was.short {
                found(format!("{} is gone", was.short.as_deref().unwrap()));
            }
            if now.takes_value != was.takes_value {
                found("a switch and a flag with a value are not the same".into());
            }
            // A flag that every script had to give may get a default.
            if now.default != was.default && !old_required.contains(name) {
                found(format!(
                    "defaults to {:?}, not {:?}",
                    now.default, was.default
                ));
            }
            if was.values.is_empty() && !now.values.is_empty() {
                found("any value is now one of a list".into());
            }
            for value in was.values.difference(&now.values) {
                if !now.values.is_empty() {
                    found(format!("value {value} is gone"));
                }
            }
        }
    }
    out
}

fn read(text: &str) -> Commands {
    serde_json::from_str(text).unwrap()
}

#[test]
fn every_command_flag_and_value_of_the_last_release_still_works() {
    let released = read(include_str!("released/commands.json"));
    assert!(released.len() > 60, "{}", released.len());
    let gone = gone(&released, &commands_of(env!("CARGO_BIN_EXE_seikika")));
    assert!(gone.is_empty(), "{gone:#?}");
}

/// The release copies `commands.json`, so it has to be right before. The diff also shows a
/// reviewer what a change does to the command line.
#[test]
fn the_committed_list_of_commands_is_current() {
    assert!(
        read(include_str!("commands.json")) == commands_of(env!("CARGO_BIN_EXE_seikika")),
        "run: cargo test -p seikika-cli --test released write_commands -- --ignored"
    );
}

/// Seeded changes: each one breaks a script.
#[test]
fn a_breaking_change_to_a_command_is_caught() {
    type Change = fn(&mut Commands);
    let cases: [(&str, Change); 7] = [
        ("verify: gone", |c| {
            c.remove("verify");
        }),
        ("report --baseline: gone", |c| {
            c.get_mut("report").unwrap().args.remove("--baseline");
        }),
        ("get ID: now required", |c| {
            let get = c.get_mut("get").unwrap();
            get.required.insert("ID".into());
        }),
        ("get --output: -o is gone", |c| {
            let get = c.get_mut("get").unwrap();
            get.args.get_mut("--output").unwrap().short = None;
        }),
        ("report --ci: a switch", |c| {
            let report = c.get_mut("report").unwrap();
            report.args.get_mut("--ci").unwrap().takes_value = true;
        }),
        ("get --output: defaults to", |c| {
            let get = c.get_mut("get").unwrap();
            get.args.get_mut("--output").unwrap().default = Some("json".into());
        }),
        ("report --collection: value live is gone", |c| {
            let report = c.get_mut("report").unwrap();
            let collection = report.args.get_mut("--collection").unwrap();
            collection.values.remove("live");
        }),
    ];
    let released = read(include_str!("released/commands.json"));
    for (want, change) in cases {
        let mut now = released.clone();
        change(&mut now);
        let found = gone(&released, &now);
        assert!(
            found.iter().any(|f| f.starts_with(want)),
            "{want}: {found:?}"
        );
    }
}

/// Writes `commands.json`. `SEIKIKA_RELEASED_BIN` names a published program instead, whose list
/// goes to `released/`.
#[test]
#[ignore = "rewrites tests/commands.json; run it after a change to the command line"]
fn write_commands() {
    let (program, file) = match std::env::var("SEIKIKA_RELEASED_BIN") {
        Ok(program) => (program, "released/commands.json"),
        Err(_) => (env!("CARGO_BIN_EXE_seikika").into(), "commands.json"),
    };
    let text = serde_json::to_string_pretty(&commands_of(&program)).unwrap() + "\n";
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    std::fs::write(tests.join(file), text).unwrap();
}

const THINGS: &str = r#"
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
const MORE: &str = r#"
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

fn portal(dir: &Path, manifest: &str, things: &[(&str, Value, &[&str])]) {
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

/// `seikika report --fixtures --baseline … --verdict …` plus `extra`: (exit code, verdict).
fn report(dir: &Path, extra: &[&str]) -> (Option<i32>, Value) {
    let (at, file) = (dir.to_str().unwrap(), |name: &str| {
        dir.join(name).to_str().unwrap().to_owned()
    });
    let (baseline, verdict) = (file("results.json"), file("verdict.json"));
    let args = [
        "report",
        at,
        "--fixtures",
        "-o",
        "json",
        "--baseline",
        &baseline,
        "--verdict",
        &verdict,
    ];
    let o = seikika(&[&args, extra].concat());
    let v = std::fs::read_to_string(verdict).expect("a verdict is always written");
    (o.status.code(), serde_json::from_str(&v).unwrap())
}

/// A repository upgrades with the baseline it has: it still matches, and the same results are
/// written the same way, finding keys included.
#[test]
fn a_baseline_that_0_20_0_wrote_still_holds() {
    let released = include_str!("released/results-v0.20.0.json");
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let baseline = dir.join("results.json");
    let things = |parts| {
        [
            ("a", json!(true), parts),
            ("b", json!(true), &[] as &[&str]),
        ]
    };
    portal(dir, THINGS, &things(&["intro", "usage"]));
    std::fs::write(&baseline, released).unwrap();
    assert_eq!(report(dir, &["--ci"]).0, Some(0));
    std::fs::remove_file(&baseline).unwrap();
    assert_eq!(report(dir, &["--update"]).0, Some(0));
    assert_eq!(std::fs::read_to_string(&baseline).unwrap(), released);

    portal(dir, THINGS, &things(&["intro", "usage", "limits"]));
    let (code, verdict) = report(dir, &["--ci"]);
    assert_eq!(code, Some(1));
    let detail = verdict["regressions"][0]["detail"].to_string();
    assert!(detail.contains("+ limits"), "{detail}");
    assert!(!detail.contains("+ intro"), "{detail}");
}

fn every_part(dir: &Path, a: &[&str]) {
    let things = [
        ("a", json!(true), a),
        ("b", json!(true), &[] as &[&str]),
        ("c", json!(false), &["intro", "usage", "limits"]),
    ];
    portal(dir, &format!("{THINGS}{}", &MORE[1..]), &things);
}

/// The baseline holds the day a campaign began, which a repository can't get back once it is lost.
#[test]
fn every_part_of_a_baseline_that_0_21_0_wrote_still_holds() {
    let released = include_str!("released/results-v0.21.0.json");
    for part in ["campaigns", "\"measure\"", "findingKeys", "waived"] {
        assert!(released.contains(part), "{part} is not covered");
    }
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let baseline = dir.join("results.json");
    every_part(dir, &["intro", "usage"]);
    std::fs::write(&baseline, released).unwrap();
    let (code, verdict) = report(dir, &["--ci"]);
    assert_eq!(code, Some(0), "{verdict}");
    // An update that has something to record keeps the rest.
    every_part(dir, &["intro"]);
    assert_eq!(report(dir, &["--update"]).0, Some(0));
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&baseline).unwrap()).unwrap();
    let released: Value = serde_json::from_str(released).unwrap();
    assert_eq!(written["campaigns"], released["campaigns"]);
    assert_eq!(
        written["results"]["size"]["thing:c"],
        released["results"]["size"]["thing:c"]
    );
}

const REVIEWED: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: things, package: builtin:git-files, runtime: remote, records: [thing], freshness: {thing: 1h}}
kinds:
  - name: Thing
    description: A thing worth judging.
    identityFrom: [connector:things]
    fields:
      title: {type: string, description: Its name.}
      hash: {type: string, description: Version of the thing.}
      reviewState:
        type: string
        computed: "inbound.assesses.size() == 0 ? 'missing' : (inbound.assesses[0].subjectHash == entity.hash ? 'fresh' : 'stale')"
    sources: {default: [connector:things]}
    map:
      - {from: things/thing, id: "'thing:' + record.name", set: "{'title': record.name, 'hash': record.hash}"}
kindExtensions:
  - kind: Assessment
    namespace: demo
    relations:
      assesses: {to: Thing, many: false}
    map:
      - from: seikika-assessments/assessment
        id: "'assessment:' + record.rubric + '/' + record.entity"
        set: "{}"
        relations: {assesses: "[record.entity]"}
scorecards:
  - name: reviewed
    kind: Thing
    owner: group:maintainers
    levels: [bronze]
    rules:
      - {name: assessed, level: bronze, check: "entity.reviewState == 'fresh'", fix: "Run seikika assess brief and write the file."}
rubrics:
  - name: thing-review
    kind: Thing
    criteria:
      - {name: useful, question: Is it useful?}
"#;

const CRITERION: &str = "      - {name: useful, question: Is it useful?}\n";
/// The same criterion and another one, each with a revision.
const REVISED: &str =
    "      - {name: useful, question: Is it useful?, revision: 2, evidenceFields: [title]}
      - {name: brief, question: Is it brief?, revision: 1}\n";

const ASSESSMENT: &str = r#"apiVersion: seikika.com/assessment/v1
entity: thing:a
rubric: thing-review
subjectHash: "0123456789ab"
assessor: {kind: agent, name: test}
at: "2026-11-20"
"#;

/// Whether a review counts as current for a portal whose rubric is `criteria`.
fn is_current(criteria: &str, rubric_hash: &str, verdicts: &str) -> (tempfile::TempDir, bool) {
    assert!(REVIEWED.contains(CRITERION));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for sub in ["fixtures", "assessments/thing-review/thing"] {
        std::fs::create_dir_all(path.join(sub)).unwrap();
    }
    let manifest = REVIEWED.replace(CRITERION, criteria);
    std::fs::write(path.join("seikika.yaml"), manifest).unwrap();
    let thing = json!({"type": "record", "kind": "thing", "externalId": "thing:a",
        "data": {"name": "a", "hash": "0123456789ab"}});
    std::fs::write(path.join("fixtures/things.ndjson"), thing.to_string()).unwrap();
    std::fs::write(
        path.join("assessments/thing-review/thing/a.yaml"),
        format!("{ASSESSMENT}rubricHash: \"{rubric_hash}\"\nverdicts:\n{verdicts}"),
    )
    .unwrap();
    let portal = path.to_str().unwrap();
    let fresh = ["assess", "check", portal, "--fixtures", "--require-fresh"];
    let current = seikika(&fresh).status.success();
    (dir, current)
}

/// The hashes are what the published 0.20.0 program computed for this portal. An assessment stores
/// them, so a new way to compute one makes every stored review outdated on the day of an upgrade.
#[test]
fn an_assessment_that_0_20_0_wrote_is_still_fresh() {
    let verdict = "  - {criterion: useful, verdict: pass, reason: It does what it says.}\n";
    let rubric = "0ed1d93f50c2362ac6bd9c7ab7141de34d69e9d8d288529fd4ed7f4270790138";
    let (dir, current) = is_current(CRITERION, rubric, verdict);
    assert!(current);

    let described = stdout(&seikika(&[
        "describe",
        "portal",
        dir.path().to_str().unwrap(),
    ]));
    let hashes: Vec<(String, String)> = described
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .map(|r| {
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            (text(&r["externalId"]), text(&r["data"]["hash"]))
        })
        .collect();
    for (id, hash) in [
        ("scorecard:demo/reviewed", "893aca62fef8"),
        ("rule:demo/reviewed/assessed", "7491a523bf99"),
        ("kind:demo/Thing", "8fd942e5a712"),
        ("field:demo/Thing.hash", "d2f638876df9"),
        ("rubric:demo/thing-review", "0ed1d93f50c2"),
        ("connector:demo/things", "c719ced1c8b1"),
        ("portal:demo", "09ea0b91768e"),
    ] {
        assert!(
            hashes.contains(&(id.into(), hash.into())),
            "{id}: {hashes:?}"
        );
    }
}

/// Criteria with revisions are versioned another way. This hash is what `seikika assess brief` of
/// the published 0.21.0 asks a reviewer to save, and a report compares it.
#[test]
fn an_assessment_of_revised_criteria_that_0_21_0_wrote_is_still_fresh() {
    let verdicts =
        "  - {criterion: useful, revision: 2, verdict: pass, reason: It does what it says.}
  - {criterion: brief, revision: 1, verdict: pass, reason: It is one line.}\n";
    let rubric = "7dc058c38792dc788b1b869db4da8bcf8b775d56df6b5d5bfd828e4549b0360d";
    let (dir, current) = is_current(REVISED, rubric, verdicts);
    assert!(current);
    let portal = dir.path().to_str().unwrap();
    let brief = [
        "assess",
        "brief",
        "thing:a",
        "--portal",
        portal,
        "--fixtures",
    ];
    let brief = stdout(&seikika(&brief));
    assert!(
        brief.contains(&format!("rubricHash: \"{rubric}\"")),
        "{brief}"
    );
}
