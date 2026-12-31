//! The ratchet as a pipeline sees it (D66, D96), end to end through the binary: `seikika report
//! --baseline` exits 1 when something gets worse, and `--verdict` says what, as data any CI system
//! can read. Each step rewrites the portal's fixtures, as a pull request would change the code.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str = r#"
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

/// A portal whose fixtures hold `things`: (name, tested, undocumented parts).
fn portal(dir: &Path, things: &[(&str, bool, &[&str])]) {
    std::fs::create_dir_all(dir.join("fixtures")).unwrap();
    std::fs::write(dir.join("seikika.yaml"), MANIFEST).unwrap();
    let lines: Vec<String> = things
        .iter()
        .map(|(name, tested, undocumented)| {
            serde_json::json!({"type": "record", "kind": "thing", "externalId": format!("thing:{name}"),
                "data": {"name": name, "tested": tested, "undocumented": undocumented}})
            .to_string()
        })
        .collect();
    std::fs::write(dir.join("fixtures/things.ndjson"), lines.join("\n")).unwrap();
}

/// `seikika report --fixtures --baseline … --verdict …` plus `extra`: (exit code, verdict).
fn report(dir: &Path, extra: &[&str]) -> (i32, Value) {
    let verdict = dir.join("verdict.json");
    let _ = std::fs::remove_file(&verdict);
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(dir)
        .args(["--fixtures", "-o", "json", "--baseline"])
        .arg(dir.join("results.json"))
        .arg("--verdict")
        .arg(&verdict)
        .args(extra)
        .output()
        .expect("seikika runs");
    let v = std::fs::read_to_string(&verdict).expect("a verdict is always written");
    (
        o.status.code().unwrap_or(-1),
        serde_json::from_str(&v).unwrap(),
    )
}

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("seikika-ratchet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn preview_explains_regressions_and_shows_an_update_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    portal(dir, &[("a", true, &["intro"])]);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    cmd.arg("report")
        .arg(dir)
        .args(["--fixtures", "--baseline"])
        .arg(dir.join("results.json"))
        .arg("--preview-update");

    let initial = cmd.output().unwrap();
    assert!(initial.status.success());
    assert!(String::from_utf8_lossy(&initial.stdout).contains("would create"));
    assert!(!dir.join("results.json").exists());
    assert_eq!(report(dir, &["--update"]).0, 0);
    let baseline = std::fs::read(dir.join("results.json")).unwrap();

    portal(dir, &[("a", true, &["intro", "usage"])]);
    let blocked = cmd.output().unwrap();
    assert_eq!(blocked.status.code(), Some(1));
    let summary = String::from_utf8_lossy(&blocked.stdout);
    assert!(summary.contains("usage"));
    assert!(!summary.contains("diff --git"));

    portal(dir, &[("a", true, &[])]);
    let improvement = cmd.output().unwrap();
    assert!(improvement.status.success());
    let summary = String::from_utf8_lossy(&improvement.stdout);
    assert!(summary.contains("would update"));
    assert!(summary.contains("diff --git"));
    assert_eq!(std::fs::read(dir.join("results.json")).unwrap(), baseline);

    let output = cmd
        .arg("--verdict")
        .arg(dir.join("results.json"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(std::fs::read(dir.join("results.json")).unwrap(), baseline);
}

#[test]
fn update_preserves_an_invalid_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    portal(dir, &[("a", true, &["intro"])]);
    let baseline = dir.join("results.json");
    for invalid in ["{", r#"{"format":"seikika-report/v1"}"#] {
        std::fs::write(&baseline, invalid).unwrap();
        let (code, verdict) = report(dir, &["--update"]);
        assert_eq!(code, 2);
        assert!(
            verdict["message"]
                .as_str()
                .unwrap()
                .contains("invalid baseline")
        );
        assert_eq!(std::fs::read_to_string(&baseline).unwrap(), invalid);
    }
}

fn use_finding_identity(dir: &Path) {
    let manifest = MANIFEST.replace(
        r#"evidence: "entity.undocumented""#,
        r#"findingIdentity: true, evidence: "entity.undocumented.map(f, {'key': f.startsWith('intro') ? 'intro' : (f.startsWith('usage') ? 'usage' : 'options'), 'text': f})""#,
    );
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
}

#[test]
fn opted_in_rules_detect_replacements_and_preserve_keys_when_findings_move() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    portal(dir, &[("a", true, &["intro at line 1", "usage at line 2"])]);
    assert_eq!(report(dir, &["--update"]).0, 0);
    use_finding_identity(dir);
    let (code, verdict) = report(dir, &["--ci"]);
    assert_eq!(code, 1);
    assert_eq!(verdict["result"], "stale");
    assert_eq!(report(dir, &["--update"]).0, 0);

    portal(dir, &[("a", true, &["intro at line 3", "usage at line 4"])]);
    use_finding_identity(dir);
    assert_eq!(report(dir, &["--ci"]).0, 0);

    portal(
        dir,
        &[("a", true, &["intro at line 3", "options at line 4"])],
    );
    use_finding_identity(dir);
    let (code, verdict) = report(dir, &["--ci"]);
    assert_eq!(code, 1);
    let regression = &verdict["regressions"][0];
    assert_eq!(regression["message"], "documented has 1 new finding(s)");
    assert!(
        regression["detail"]
            .to_string()
            .contains("+ options at line 4")
    );
    assert!(!regression["detail"].to_string().contains("intro at line 3"));

    portal(dir, &[("a", true, &["intro at line 3", "intro at line 5"])]);
    use_finding_identity(dir);
    let (code, verdict) = report(dir, &["--update"]);
    assert_eq!(code, 1);
    assert_eq!(verdict["written"], false);
}

#[test]
fn a_falling_ratchet_fails_the_pipeline_and_says_why() {
    let dir = scratch();
    portal(&dir, &[("a", true, &["intro"])]);

    // No baseline yet: --ci fails, --update creates it, then the ratchet passes.
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("missing-baseline")));
    let (code, v) = report(&dir, &["--update"]);
    assert_eq!(
        (code, &v["result"], &v["written"]),
        (0, &"pass".into(), &true.into())
    );
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!(
        (code, &v["result"], &v["mode"]),
        (0, &"pass".into(), &"ci".into())
    );

    // Worse: a failing rule's evidence grows, and another rule starts failing.
    portal(&dir, &[("a", false, &["intro", "usage"])]);
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("regressed")));
    let messages: Vec<(&str, &str, &str)> = v["regressions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["scorecard"].as_str().unwrap(),
                r["entity"].as_str().unwrap(),
                r["message"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        messages,
        [
            ("quality", "thing:a", "documented evidence grew 1 → 2"),
            ("quality", "thing:a", "tested now fails")
        ]
    );
    // Each regression carries its root cause: the rule's evidence now (the baseline recorded
    // its items' keys, so only the new one is listed), and where it came from.
    assert_eq!(
        v["regressions"][0]["detail"],
        serde_json::json!([
            "documented: + usage",
            "documented: and 1 already in the baseline",
            "from: connector things, record thing thing:a"
        ])
    );
    // --update refuses to record a regression.
    let (code, v) = report(&dir, &["--update"]);
    assert_eq!((code, &v["written"]), (1, &false.into()));

    // A new entity below the scorecard's floor is a regression too.
    portal(&dir, &[("a", true, &["intro"]), ("b", false, &[])]);
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("regressed")));
    assert_eq!(v["regressions"][0]["entity"], "thing:b");

    // Better but not recorded: stale fails --ci only; --update records it.
    portal(&dir, &[("a", true, &[])]);
    let (code, v) = report(&dir, &[]);
    assert_eq!(
        (code, &v["result"], &v["mode"]),
        (0, &"stale".into(), &"check".into())
    );
    assert_eq!(v["improvements"][0]["message"], "documented now passes");
    assert_eq!(report(&dir, &["--ci"]).0, 1);
    assert_eq!(report(&dir, &["--update"]).0, 0);
    assert_eq!(report(&dir, &["--ci"]).1["result"], "pass");

    // A portal that doesn't load is an error (exit 2), and still has a verdict.
    std::fs::write(dir.join("seikika.yaml"), "kinds: 3\n").unwrap();
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (2, Some("error")));
    assert!(v["message"].as_str().is_some_and(|m| !m.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A gate prints its verdict, not the report: with --baseline and neither -o nor --out, stdout
/// says what changed, marking new evidence, and nothing else. A baseline written before
/// evidence keys still works (the whole grown list is shown); it isn't stale for lacking them,
/// and --update adds them.
#[test]
fn a_gate_prints_what_changed() {
    let dir = std::env::temp_dir().join(format!("seikika-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let run = |extra: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(&dir)
            .args(["--fixtures", "--baseline"])
            .arg(dir.join("results.json"))
            .args(extra)
            .output()
            .expect("seikika runs");
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (
            o.status.code().unwrap_or(-1),
            text(&o.stdout),
            text(&o.stderr),
        )
    };
    portal(&dir, &[("a", true, &["intro", "setup 1"])]);
    assert_eq!(run(&["--update"]).0, 0);
    let baseline = dir.join("results.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(
        doc["evidence"]["quality"]["thing:a"]["documented"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );

    // `setup 1` moved to `setup 2` (same key); `usage` is new.
    portal(&dir, &[("a", true, &["intro", "setup 2", "usage"])]);
    let (code, out, err) = run(&[]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert!(out.starts_with("✗ worse   thing:a · quality\n"), "{out}");
    assert!(out.contains("    documented: + usage\n"), "{out}");
    assert!(
        out.contains("and 2 finding(s) already in the baseline\n"),
        "{out}"
    );
    assert!(!out.contains("from: connector"), "{out}");
    assert!(out.contains("every scorecard: add -o md"), "{out}");
    assert!(!out.contains("# "), "no report body: {out}");
    // Asked for, the report is on stdout and the verdict on stderr, as before.
    let (_, out, err) = run(&["-o", "md"]);
    assert!(
        out.contains("quality") && err.contains("✗ worse   thing:a"),
        "{out}"
    );

    // An old baseline, without keys: the whole grown list, and not stale once fixed.
    let mut old = doc.clone();
    old.as_object_mut().unwrap().remove("evidence");
    std::fs::write(&baseline, serde_json::to_string(&old).unwrap()).unwrap();
    let (_, out, _) = run(&[]);
    assert!(
        out.contains("documented: intro\n") && out.contains("documented: usage\n"),
        "{out}"
    );
    portal(&dir, &[("a", true, &["intro", "setup 3"])]);
    let (code, out, _) = run(&["--ci"]);
    assert_eq!(code, 0, "{out}");
    let (code, out, _) = run(&["--update"]);
    assert!(
        code == 0 && out.contains("updated its evidence keys"),
        "{out}"
    );
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&baseline).unwrap()).unwrap();
    assert_eq!(
        doc["evidence"]["quality"]["thing:a"]["documented"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// One finding, one line: when several rules, or several entities, report the same new item, the
/// summary shows it once, after every rule (and other entity) that reports it. The verdict
/// document keeps each regression's own detail.
#[test]
fn a_finding_several_rules_report_is_one_line() {
    let dir = std::env::temp_dir().join(format!("seikika-fold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let both = format!(
        "{MANIFEST}  - name: docs\n    kind: Thing\n    owner: group:maintainers\n    levels: [gold]\n    rules:\n      - {{name: all-documented, level: gold, check: \"entity.undocumented.size() == 0\", evidence: \"entity.undocumented\"}}\n"
    );
    let write = |things: &[(&str, &[&str])]| {
        portal(
            &dir,
            &things
                .iter()
                .map(|(n, u)| (*n, true, *u))
                .collect::<Vec<_>>(),
        );
        std::fs::write(dir.join("seikika.yaml"), &both).unwrap();
    };
    let run = |extra: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(&dir)
            .args(["--fixtures", "--baseline"])
            .arg(dir.join("results.json"))
            .args(extra)
            .output()
            .expect("seikika runs");
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    };
    write(&[("a", &[]), ("b", &[])]);
    assert_eq!(run(&["--update"]).0, 0);
    write(&[("a", &["usage"]), ("b", &["usage"])]);
    let (code, out) = run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with("✗ worse   thing:a · docs, quality\n"),
        "{out}"
    );
    assert!(
        out.contains("    all-documented, all-documented (thing:b), documented, documented (thing:b): + usage\n"),
        "{out}"
    );
    assert_eq!(out.matches("usage").count(), 1, "{out}");
    assert!(!out.contains("thing:b ·"), "{out}");
    assert!(out.contains("baseline: 4 regression(s)"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule an agent's assessment decides is marked as judged wherever text names it: in the gate's
/// summary and in the markdown report, each with the legend that explains the mark.
#[test]
fn judged_rules_are_marked_in_the_gate_and_the_markdown() {
    let dir = std::env::temp_dir().join(format!("seikika-judged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = MANIFEST
        .replace(
            "      undocumented: {type: list, items: string, description: Its undocumented parts.}\n",
            "      undocumented: {type: list, items: string, description: Its undocumented parts.}\n      reviewFailing: {type: list, items: string, description: What its review failed., computed: \"inbound.assesses.size() == 0 ? [] : inbound.assesses[0].failing\"}\n",
        )
        .replace("scorecards:\n", r#"kindExtensions:
  - kind: Assessment
    namespace: review
    description: Links an agent's review to the thing it reviewed.
    relations:
      assesses: {to: Thing, many: false, unresolved: ignore}
    map:
      - {from: seikika-assessments/assessment, id: "'assessment:' + record.rubric + '/' + record.entity", set: "{}", relations: {assesses: "[record.entity]"}}
scorecards:
  - name: review
    kind: Thing
    owner: group:maintainers
    levels: [bronze]
    rules:
      - {name: passes-review, level: bronze, check: "entity.reviewFailing.size() == 0", evidence: "entity.reviewFailing"}
"#);
    let write = |failing: &[&str]| {
        portal(&dir, &[("a", true, &[])]);
        std::fs::write(dir.join("seikika.yaml"), &manifest).unwrap();
        // The core's connector feeds the reserved Assessment kind.
        let review = serde_json::json!({"type": "record", "kind": "assessment", "externalId": "assessment:thing:a",
            "data": {"entity": "thing:a", "rubric": "review", "subjectHash": "0", "failing": failing}});
        std::fs::write(
            dir.join("fixtures/seikika-assessments.ndjson"),
            review.to_string(),
        )
        .unwrap();
    };
    let run = |extra: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(&dir)
            .args(["--fixtures", "--baseline"])
            .arg(dir.join("results.json"))
            .args(extra)
            .output()
            .expect("seikika runs");
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (
            o.status.code().unwrap_or(-1),
            text(&o.stdout),
            text(&o.stderr),
        )
    };
    write(&[]);
    let (code, out, err) = run(&["--update"]);
    assert_eq!(code, 0, "{out}{err}");
    write(&["cites-nothing"]);
    let (code, out, _) = run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("    passes-review ✦: + cites-nothing\n"),
        "{out}"
    );
    assert!(
        out.contains("✦ agent-judged: an agent's assessment decides the rule"),
        "{out}"
    );
    assert!(!out.contains("tested ✦"), "{out}");
    let (_, md, _) = run(&["-o", "md"]);
    assert!(
        md.contains("## review  (none: 1) · every rule agent-judged ✦"),
        "{md}"
    );
    assert!(
        md.contains("`thing:a`: passes-review ✦\n  - passes-review ✦: cites-nothing"),
        "{md}"
    );
    assert!(md.contains("\n## quality  (silver: 1)\n"), "{md}");

    // The same failing assessment remains visible when the scorecard is advisory.
    let advisory = manifest.replace(
        "  - name: review\n    kind: Thing",
        "  - name: review\n    ratchet: {advisory: true}\n    kind: Thing",
    );
    std::fs::write(dir.join("seikika.yaml"), advisory).unwrap();
    let (code, md, err) = run(&["-o", "md"]);
    assert_eq!(code, 0, "{md}{err}");
    assert!(md.contains("passes-review ✦: cites-nothing"), "{md}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A repository level over `quality`: its regression names the scorecard that fell and the
/// entity that made it fall, with that entity's evidence (docs/design/root-causes.md).
const AGGREGATE: &str = r#"
  - name: Repo
    description: The repository, rolling up its scorecards.
    identityFrom: [connector:things]
    fields:
      watch: {type: list, items: string, description: The scorecards it rolls up.}
    sources: {default: [connector:things]}
    map:
      - {from: things/repo, id: "'repo:' + record.name", set: "{'watch': record.watch}"}
"#;

#[test]
fn a_repository_level_regression_names_its_root_cause() {
    let dir = std::env::temp_dir().join(format!("seikika-causes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = MANIFEST
        .replace("records: [thing]", "records: [thing, repo]")
        .replace(
            "scorecards:\n",
            &format!("{}scorecards:\n", AGGREGATE.trim_start_matches('\n')),
        )
        + r#"  - name: repo-level
    kind: Repo
    owner: group:maintainers
    levels: [bronze]
    rules:
      - {name: constituents-at-least-bronze, level: bronze, check: "cards.all(c, c.rank >= 1)",
         evidence: "cards.filter(c, c.rank < 1).map(c, c.name + ' is ' + c.level)", fix: "Raise each one to bronze."}
"#;
    let write = |things: &[(&str, bool)]| {
        std::fs::create_dir_all(dir.join("fixtures")).unwrap();
        std::fs::write(dir.join("seikika.yaml"), &manifest).unwrap();
        let mut lines = vec![
            serde_json::json!({"type": "record", "kind": "repo", "externalId": "repo:r",
            "data": {"name": "r", "watch": ["quality"]}})
            .to_string(),
        ];
        lines.extend(things.iter().map(|(name, tested)| {
            serde_json::json!({"type": "record", "kind": "thing", "externalId": format!("thing:{name}"),
                "data": {"name": name, "tested": tested, "undocumented": []}})
            .to_string()
        }));
        std::fs::write(dir.join("fixtures/things.ndjson"), lines.join("\n")).unwrap();
    };
    write(&[("a", true)]);
    let (code, _) = report(&dir, &["--update"]);
    assert_eq!(code, 0);
    // `a` loses its test: quality falls to none, so the repository level fails.
    write(&[("a", false)]);
    let (code, v) = report(&dir, &[]);
    assert_eq!(code, 1);
    let level = v["regressions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["scorecard"] == "repo-level")
        .expect("the repository level regressed");
    let fell = &level["causes"][0];
    assert_eq!(
        (fell["scorecard"].as_str(), fell["message"].as_str()),
        (Some("quality"), Some("fell silver → none"))
    );
    let cause = &fell["causes"][0];
    assert_eq!(
        (cause["entity"].as_str(), cause["message"].as_str()),
        (Some("thing:a"), Some("tested now fails"))
    );
    assert_eq!(
        cause["detail"][0],
        "from: connector things, record thing thing:a"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule whose data is missing although its connector ran (a kit's `optional: true` tool that
/// isn't installed) is unknown. A plain check passes then; `--fail-on-unknown` fails it.
#[test]
fn fail_on_unknown_catches_a_missing_tool() {
    let dir = std::env::temp_dir().join(format!("seikika-unknown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[])]);
    assert_eq!(report(&dir, &["--update"]).0, 0);
    // The record arrives with no value for `tested`: the rule reading it can't be evaluated.
    std::fs::write(
        dir.join("fixtures/things.ndjson"),
        serde_json::json!({"type": "record", "kind": "thing", "externalId": "thing:a",
            "data": {"name": "a", "tested": null, "undocumented": []}})
        .to_string(),
    )
    .unwrap();
    let (code, v) = report(&dir, &[]);
    assert_eq!((code, v["unknownRules"].as_u64()), (0, Some(1)), "{v}");
    let (code, v) = report(&dir, &["--fail-on-unknown"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("unknown")), "{v}");

    let initial = dir.join("first.json");
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(&dir)
        .args(["--fixtures", "--baseline"])
        .arg(&initial)
        .arg("--preview-update")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("1 rule outcome(s) unknown"), "{text}");
    assert!(!text.contains("diff --git"), "{text}");
    let baseline = dir.join("results.json");
    std::fs::rename(&baseline, &initial).unwrap();
    let (code, v) = report(&dir, &["--update"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("unknown")), "{v}");
    assert!(!baseline.exists());
    std::fs::rename(initial, baseline).unwrap();

    // When the same absence is caused by an explicit skip, strict mode
    // preserves the unknown evidence and permits the report.
    let manifest = MANIFEST.replace(
        "{name: tested, level: bronze, check:",
        "{name: tested, level: bronze, dataFrom: things, check:",
    );
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let (code, v) = report(&dir, &["--fail-on-unknown", "--skip", "things"]);
    assert_eq!((code, v["unknownRules"].as_u64()), (0, Some(1)), "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--accept` restarts a campaign over the accepted scorecard, keeping the start it replaced
/// under `restartedFrom`; with `--keep-campaigns` the start stays, and the campaign goes backwards.
#[test]
fn accept_restarts_campaigns_unless_kept() {
    let dir = std::env::temp_dir().join(format!("seikika-keep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", false, &[]), ("b", true, &[])]);
    let manifest = MANIFEST.to_owned()
        + "campaigns:\n  - name: tested\n    owner: group:maintainers\n    title: Every thing tested\n    includes: [{scorecard: quality, rules: [tested]}]\n";
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let campaign = |dir: &Path| {
        let b: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("results.json")).unwrap())
                .unwrap();
        b["campaigns"]["tested"].clone()
    };
    assert_eq!(report(&dir, &["--update"]).0, 0);
    assert_eq!(campaign(&dir)["short"], 1);
    // A second thing stops being tested: a regression, accepted for the quality scorecard.
    let reset = |dir: &Path, tested_b: bool| {
        let lines: Vec<String> = [("a", false), ("b", tested_b)]
            .iter()
            .map(|(n, t)| serde_json::json!({"type": "record", "kind": "thing", "externalId": format!("thing:{n}"),
                "data": {"name": n, "tested": t, "undocumented": []}}).to_string())
            .collect();
        std::fs::write(dir.join("fixtures/things.ndjson"), lines.join("\n")).unwrap();
    };
    reset(&dir, false);
    let before = std::fs::read_to_string(dir.join("results.json")).unwrap();
    assert_eq!(
        report(
            &dir,
            &["--update", "--accept", "quality", "--keep-campaigns"]
        )
        .0,
        0
    );
    assert_eq!(
        campaign(&dir)["short"],
        1,
        "kept: the start stays at 1 short"
    );
    std::fs::write(dir.join("results.json"), before).unwrap();
    assert_eq!(report(&dir, &["--update", "--accept", "quality"]).0, 0);
    let c = campaign(&dir);
    assert_eq!(
        (c["short"].as_u64(), c["restartedFrom"]["short"].as_u64()),
        (Some(2), Some(1)),
        "{c}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delegated_hold_changes_only_the_matching_gate_and_keeps_the_raw_baseline() {
    use seikika_model::rebellion::{self, Command as Decision};
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("seikika-hold-ratchet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[]), ("b", true, &[])]);
    assert_eq!(report(&dir, &["--update"]).0, 0);
    let baseline = std::fs::read(dir.join("results.json")).unwrap();
    let m: seikika_model::Manifest = serde_norway::from_str(MANIFEST).unwrap();
    let sc = &m.scorecards[0];
    let binding = json!({"id":"binding","issuer":"release","standard":"tested","revision":"1",
        "scope":"thing:a","scorecard":"quality","rule":"tested","ruleDigest":rebellion::rule_digest(sc,&sc.rules[0]),
        "publish":true,"delegates":["team"],"gateOwners":["gatekeeper"]});
    let mut charter = json!({"adopter":"sample","assignments":[binding.clone()]});
    let path = dir.join(rebellion::POLICY_FILE);
    std::fs::write(&path, charter.to_string()).unwrap();
    portal(&dir, &[("a", false, &[]), ("b", true, &[])]);
    let now = seikika_api::report::rebellion::now();
    let action = |actor: &str, event: Value| {
        let mut data = json!({"caseId":"release","assignment":"binding","revision":"1",
            "reason":"unpublished narrative","evidence":"private://attachments/internal-88"});
        data.as_object_mut()
            .unwrap()
            .extend(event.as_object().unwrap().clone());
        let command: Decision = serde_json::from_value(data).unwrap();
        rebellion::apply(&dir, actor, &command, now).unwrap();
    };
    action("team", json!({"eventId":"e1","action":"reject"}));
    assert_eq!(report(&dir, &["--ci"]).0, 1);
    action(
        "gatekeeper",
        json!({"eventId":"e2","previous":"e1","action":"hold","until":now+600}),
    );
    let (code, verdict) = report(&dir, &["--ci"]);
    assert_eq!(code, 0, "{verdict}");
    assert_eq!(
        verdict["heldRegressions"][0]["holdCases"],
        json!(["release"])
    );
    assert_eq!(verdict["counterfactualExitCode"], 1);
    assert_eq!(verdict["regressions"], json!([]));
    assert_eq!(report(&dir, &["--update", "--accept", "quality"]).0, 1);
    assert_eq!(std::fs::read(dir.join("results.json")).unwrap(), baseline);

    let web = dir.join("web");
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(&dir)
        .args(["--fixtures", "-o", "web", "--out"])
        .arg(&web)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let raw = std::fs::read_to_string(web.join("report.json")).unwrap();
    let published: Value = serde_json::from_str(&raw).unwrap();
    assert!(!raw.contains("unpublished narrative") && !raw.contains("private://attachments"));
    assert_eq!(
        published["rebellion"]["assignments"][0]["cases"][0]["gate"],
        "held"
    );
    assert_eq!(published["rebellionSummary"]["activeRejections"], 1);
    assert_eq!(
        published["scores"]["quality"]["thing:a"]["rules"]["tested"],
        "fail"
    );

    portal(&dir, &[("a", false, &[]), ("b", false, &[])]);
    assert_eq!(
        report(&dir, &["--ci"]).1["regressions"][0]["entity"],
        "thing:b"
    );
    portal(&dir, &[("a", false, &[]), ("b", true, &[])]);
    let mut reserved = binding;
    reserved["id"] = json!("second-source");
    reserved["issuer"] = json!("org");
    charter["assignments"]
        .as_array_mut()
        .unwrap()
        .push(reserved);
    std::fs::write(&path, charter.to_string()).unwrap();
    assert_eq!(report(&dir, &["--ci"]).0, 1);
    charter["assignments"].as_array_mut().unwrap().pop();
    std::fs::write(&path, charter.to_string()).unwrap();
    std::fs::write(
        dir.join("seikika.yaml"),
        MANIFEST.replace("Add a test.", "Exercise this path."),
    )
    .unwrap();
    assert_eq!(report(&dir, &["--ci"]).0, 1);
    portal(&dir, &[("a", false, &[]), ("b", true, &[])]);
    action(
        "gatekeeper",
        json!({"eventId":"e3","previous":"e2","action":"restore"}),
    );
    assert_eq!(report(&dir, &["--ci"]).0, 1);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A held failure and an unknown data source can coexist on a previously clean
/// compact row. The floor still needs the unknown result, even in ordinary check mode.
#[test]
fn compact_hold_preserves_unknown_coverage_and_other_failures() {
    use seikika_model::rebellion;
    use serde_json::json;

    let dir = std::env::temp_dir().join(format!("seikika-compact-hold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[])]);
    let manifest = MANIFEST.replace("newEntitiesAtLeast: bronze", "newEntitiesAtLeast: silver");
    std::fs::write(dir.join("seikika.yaml"), &manifest).unwrap();
    assert_eq!(report(&dir, &["--update"]).0, 0);
    let baseline = std::fs::read(dir.join("results.json")).unwrap();

    let model: seikika_model::Manifest = serde_norway::from_str(&manifest).unwrap();
    let sc = &model.scorecards[0];
    let binding = json!({"id":"docs","issuer":"release","standard":"documentation","revision":"1",
        "scope":"thing:a","scorecard":"quality","rule":"documented",
        "ruleDigest":rebellion::rule_digest(sc,&sc.rules[1]),"delegates":["team"],"gateOwners":["owner"]});
    std::fs::write(
        dir.join(rebellion::POLICY_FILE),
        json!({"adopter":"demo","assignments":[binding]}).to_string(),
    )
    .unwrap();
    let now = seikika_api::report::rebellion::now();
    for (actor, event_id, predecessor, action, expiry) in [
        ("team", "declare", None, "reject", None),
        ("owner", "hold", Some("declare"), "hold", Some(now + 600)),
    ] {
        let command = serde_json::from_value(json!({
            "caseId":"docs-case","assignment":"docs","revision":"1","eventId":event_id,
            "previous":predecessor,"action":action,"until":expiry,"reason":"pending charter review"
        }))
        .unwrap();
        rebellion::apply(&dir, actor, &command, now).unwrap();
    }
    let write_fixture = |tested: Value| {
        let row = json!({"type":"record","kind":"thing","externalId":"thing:a",
            "data":{"name":"a","tested":tested,"undocumented":["intro"]}});
        std::fs::write(dir.join("fixtures/things.ndjson"), row.to_string()).unwrap();
    };
    write_fixture(Value::Null);
    for flags in [vec![], vec!["--ci"], vec!["--fail-on-unknown"]] {
        let (code, v) = report(&dir, &flags);
        assert_eq!(code, 1, "{v}");
        assert_eq!(v["result"], "regressed");
        assert_eq!(v["unknownRules"], 1);
        assert_eq!(v["heldRegressions"][0]["rules"], json!(["documented"]));
        assert!(
            v["regressions"][0]["message"]
                .as_str()
                .unwrap()
                .contains("unknown (tested)"),
            "{v}"
        );
    }
    write_fixture(json!(false));
    let (code, v) = report(&dir, &[]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["heldRegressions"][0]["rules"], json!(["documented"]));
    assert!(
        v["regressions"][0]["message"]
            .as_str()
            .unwrap()
            .contains("tested now fails")
    );
    assert_eq!(report(&dir, &["--update", "--accept", "quality"]).0, 1);
    assert_eq!(std::fs::read(dir.join("results.json")).unwrap(), baseline);
    write_fixture(json!(true));
    assert_eq!(report(&dir, &["--ci"]).0, 0);

    // A legacy baseline can move from unknown to a first observed failure.
    // An update must still protect the baseline from that held failure.
    let baseline_file = dir.join("results.json");
    let mut stored: Value = serde_json::from_slice(&baseline).unwrap();
    stored["results"]["quality"]["thing:a"] = json!({"level": "silver", "unknown": ["documented"]});
    let before = serde_json::to_vec(&stored).unwrap();
    std::fs::write(&baseline_file, &before).unwrap();
    write_fixture(json!(true));
    let (code, v) = report(&dir, &["--update", "--accept", "quality"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"], "baseline-protected");
    assert_eq!(std::fs::read(baseline_file).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The private pipeline verdict attributes all gate decisions. The report shared with
/// another portal carries only case IDs whose assignments were published.
#[test]
fn report_exports_only_public_hold_attribution() {
    use seikika_model::rebellion;
    use serde_json::json;

    let dir =
        std::env::temp_dir().join(format!("seikika-visibility-ratchet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[])]);
    assert_eq!(report(&dir, &["--update"]).0, 0);
    let baseline_path = dir.join("results.json");
    let original_baseline = std::fs::read(&baseline_path).unwrap();
    let model: seikika_model::Manifest = serde_norway::from_str(MANIFEST).unwrap();
    let sc = &model.scorecards[0];
    let pin = rebellion::rule_digest(sc, &sc.rules[0]);
    let assignment = |id, publish| {
        json!({"id":id,"issuer":id,"standard":"testing","revision":"1",
        "scope":"thing:a","scorecard":"quality","rule":"tested","ruleDigest":pin,
        "publish":publish,"delegates":["team"],"gateOwners":["team"]})
    };
    let mut charter = json!({"adopter":"sample","assignments":[assignment("external", false), assignment("shared", true)]});
    let policy = dir.join(rebellion::POLICY_FILE);
    std::fs::write(&policy, charter.to_string()).unwrap();
    let now = seikika_api::report::rebellion::now();
    let private_id = "internal-review-confidential";
    let public_id = "published-case";
    for (assignment, id) in [("external", private_id), ("shared", public_id)] {
        for event in [
            json!({"eventId":"r","action":"reject"}),
            json!({"eventId":"h","previous":"r","action":"hold","until":now+600}),
        ] {
            let mut cmd = json!({"caseId":id,"assignment":assignment,"revision":"1","reason":"local-only rationale"});
            cmd.as_object_mut()
                .unwrap()
                .extend(event.as_object().unwrap().clone());
            rebellion::apply(&dir, "team", &serde_json::from_value(cmd).unwrap(), now).unwrap();
        }
    }
    portal(&dir, &[("a", false, &[])]);
    let export = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(&dir)
            .args(["--fixtures", "--ci", "--baseline"])
            .arg(&baseline_path)
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!String::from_utf8_lossy(&out.stderr).contains(private_id));
        String::from_utf8(out.stdout).unwrap()
    };
    let stdout = export(&["-o", "json", "--verdict", "local-verdict.json"]);
    let published: Value = serde_json::from_str(&stdout).unwrap();
    let local: Value =
        serde_json::from_slice(&std::fs::read(dir.join("local-verdict.json")).unwrap()).unwrap();
    assert_eq!(
        local["heldRegressions"][0]["holdCases"],
        json!([private_id, public_id])
    );
    assert_eq!(
        published["gateVerdict"]["heldRegressions"][0]["holdCases"],
        json!([public_id])
    );
    assert!(!stdout.contains(private_id));
    assert_eq!(published["gateVerdict"]["counterfactualExitCode"], 1);

    charter["assignments"][1]["publish"] = json!(false);
    std::fs::write(&policy, charter.to_string()).unwrap();
    export(&["-o", "json", "--out", "public-report.json"]);
    let raw = std::fs::read_to_string(dir.join("public-report.json")).unwrap();
    let private_only: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        private_only["gateVerdict"]["heldRegressions"][0]["holdCases"],
        json!([])
    );
    assert!(private_only.get("rebellion").is_none());
    let gate_summary = export(&[]);
    export(&["--out", "public-report.md"]);
    let markdown = std::fs::read_to_string(dir.join("public-report.md")).unwrap();
    for rendered in [raw, gate_summary, markdown] {
        assert!(!rendered.contains(private_id) && !rendered.contains(public_id));
    }
    assert_eq!(std::fs::read(baseline_path).unwrap(), original_baseline);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn independently_reviewed_inventory_guards_subject_removal() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let manifest = MANIFEST.replace(
        "    kind: Thing",
        "    expectedInventory: roster.json\n    kind: Thing",
    );
    let configure = || std::fs::write(dir.join("seikika.yaml"), &manifest).unwrap();
    let roster = dir.join("roster.json");
    let baseline = dir.join("results.json");
    portal(dir, &[("a", true, &[]), ("b", true, &[])]);
    configure();
    let (code, v) = report(dir, &["--update"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["coverage"]["quality"]["status"], "unknown");
    assert!(!baseline.exists());

    std::fs::write(&roster, r#"{"subjects":["thing:b","thing:a"]}"#).unwrap();
    let (code, v) = report(dir, &["--update"]);
    assert_eq!(code, 0, "{v}");
    let first = v["coverage"]["quality"].clone();
    assert_eq!(first["observedExpected"], 2);
    assert_eq!(first["source"], "roster.json");
    assert!(first["revision"].as_str().unwrap().starts_with("sha256:"));
    let initial = std::fs::read(&baseline).unwrap();

    // Keep the number of observations constant but replace b and regress a.
    portal(dir, &[("a", false, &[]), ("c", true, &[])]);
    configure();
    for flags in [&["--ci"][..], &["--update", "--accept", "quality"]] {
        let (code, v) = report(dir, flags);
        assert_eq!(code, 1, "{v}");
        assert_eq!(v["result"], "incomplete");
        assert_eq!(
            v["coverage"]["quality"]["missing"],
            serde_json::json!(["thing:b"])
        );
        assert_eq!(v["regressions"][0]["entity"], "thing:a");
        assert_eq!(v["written"], false);
        assert_eq!(v["coverage"]["quality"]["reported"], 2);
        assert_eq!(v["coverage"]["quality"]["observedExpected"], 1);
        assert_eq!(std::fs::read(&baseline).unwrap(), initial);
    }
    // A row that is out of scope is distinct from an absent observation.
    std::fs::write(
        dir.join("seikika.yaml"),
        manifest.replace("    rules:", "    appliesTo: entity.tested\n    rules:"),
    )
    .unwrap();
    let (code, v) = report(dir, &["--ci"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(
        v["coverage"]["quality"]["skipped"],
        serde_json::json!(["thing:a"])
    );

    portal(dir, &[("a", true, &[])]);
    configure();
    for invalid in [
        "{}",
        "broken",
        r#"{"subjects":[]}"#,
        r#"{"subjects":["thing:a","thing:a"]}"#,
    ] {
        std::fs::write(&roster, invalid).unwrap();
        let (code, v) = report(dir, &["--update"]);
        assert_eq!(code, 1, "{v}");
        assert_eq!(v["coverage"]["quality"]["status"], "unknown");
        assert_eq!(std::fs::read(&baseline).unwrap(), initial);
    }
    std::fs::write(&roster, r#"{"subjects":["thing:a"]}"#).unwrap();
    let (code, v) = report(dir, &["--ci"]);
    assert_eq!(v["coverage"]["quality"]["status"], "complete");
    assert_ne!(v["coverage"]["quality"]["revision"], first["revision"]);
    assert_eq!((code, v["result"].as_str()), (1, Some("stale")));
    assert_eq!(report(dir, &["--update"]).0, 0);
    assert_eq!(report(dir, &["--ci"]).0, 0);
    std::fs::write(dir.join("fixtures/things.ndjson"), r#"{"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a","tested":null,"undocumented":[]}}"#).unwrap();
    let (code, v) = report(dir, &["--fail-on-unknown"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"], "unknown");
    assert_eq!(v["coverage"]["quality"]["status"], "complete");
    assert_eq!(
        v["coverage"]["quality"]["unknown"],
        serde_json::json!(["thing:a"])
    );
    assert_eq!(v["unknownRules"], 1);
}

#[test]
fn scoped_waiver_cannot_supply_an_absent_observation() {
    let repo = tempfile::tempdir().unwrap();
    let portal_dir = repo.path().join(".seikika");
    let decisions = repo.path().join("docs/decisions");
    std::fs::create_dir_all(&decisions).unwrap();
    let decision = "D01M7W5BEAG0000000000000000";
    std::fs::write(
        decisions.join(format!("{decision}.md")),
        "Accepted in this fixture.",
    )
    .unwrap();
    let manifest = format!(
        "{}\nwaivers:\n  - {{scorecard: quality, entity: 'thing:b', rule: tested, decision: {decision}, expires: 2099-12-31, reason: Approved exception.}}\n",
        MANIFEST.replace(
            "    kind: Thing",
            "    expectedInventory: roster.json\n    kind: Thing"
        )
    );
    portal(&portal_dir, &[("a", true, &[]), ("b", false, &[])]);
    std::fs::write(
        portal_dir.join("roster.json"),
        r#"{"subjects":["thing:a","thing:b"]}"#,
    )
    .unwrap();
    std::fs::write(portal_dir.join("seikika.yaml"), &manifest).unwrap();
    let (code, v) = report(&portal_dir, &["--update"]);
    assert_eq!(code, 0, "{v}");
    let baseline: Value =
        serde_json::from_slice(&std::fs::read(portal_dir.join("results.json")).unwrap()).unwrap();
    assert_eq!(
        baseline["results"]["quality"]["thing:b"]["waived"][0],
        "tested"
    );
    portal(&portal_dir, &[("a", true, &[])]);
    std::fs::write(portal_dir.join("seikika.yaml"), &manifest).unwrap();
    let (code, v) = report(&portal_dir, &["--ci"]);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["coverage"]["quality"]["missing"][0], "thing:b");
    // Without the opt-in the original check still allows the disappearance.
    std::fs::write(portal_dir.join("seikika.yaml"), MANIFEST).unwrap();
    let (code, v) = report(&portal_dir, &["--fail-on-unknown"]);
    assert_eq!(code, 0, "{v}");
    assert!(v.get("coverage").is_none());
}

/// A waiver holds until its `expires` day or until a file it pins changes; then the rule fails
/// again, the ratchet blocks, and stderr names the lapsed waiver (D01M8Z2FXGPT86NTKBEAVKGYMW1).
#[test]
fn a_waiver_lapses_at_its_expiry_or_when_a_pinned_file_changes() {
    let repo = tempfile::tempdir().unwrap();
    let portal_dir = repo.path().join(".seikika");
    let decisions = repo.path().join("docs/decisions");
    std::fs::create_dir_all(&decisions).unwrap();
    let decision = "D01M7W5BEAG0000000000000000";
    std::fs::write(
        decisions.join(format!("{decision}.md")),
        "decided: 2026-01-01\n",
    )
    .unwrap();
    portal(&portal_dir, &[("a", true, &[]), ("b", false, &[])]);
    let pinned = portal_dir.join("pinned.txt");
    std::fs::write(&pinned, "v1").unwrap();
    let v1 = "3bfc269594ef649228e9a74bab00f042efc91d5acc6fbee31a382e80d42388fe";
    let waiver = |extra: &str| {
        format!(
            "{MANIFEST}\nwaivers:\n  - {{scorecard: quality, entity: 'thing:b', rule: tested, decision: {decision}, reason: Approved exception., {extra}}}\n"
        )
    };
    let write = |m: &str| std::fs::write(portal_dir.join("seikika.yaml"), m).unwrap();
    write(&waiver(&format!(
        "expires: 2099-12-31, until: [{{file: pinned.txt, sha256: {v1}}}]"
    )));
    let (code, v) = report(&portal_dir, &["--update"]);
    assert_eq!(code, 0, "{v}");
    let baseline: Value =
        serde_json::from_slice(&std::fs::read(portal_dir.join("results.json")).unwrap()).unwrap();
    assert_eq!(
        baseline["results"]["quality"]["thing:b"]["waived"][0],
        "tested"
    );
    assert_eq!(report(&portal_dir, &["--ci"]).0, 0);

    // The pinned file changes: the waiver lapses and the rule fails again.
    std::fs::write(&pinned, "v2").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(&portal_dir)
        .args(["--fixtures", "-o", "json", "--ci", "--baseline"])
        .arg(portal_dir.join("results.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("no longer applies: pinned.txt changed"),
        "{stderr}"
    );

    // Past its expiry, likewise.
    std::fs::write(&pinned, "v1").unwrap();
    write(&waiver("expires: 2020-01-01"));
    let out = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(&portal_dir)
        .args(["--fixtures", "-o", "json", "--ci", "--baseline"])
        .arg(portal_dir.join("results.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("no longer applies: expired after 2020-01-01"),
        "{stderr}"
    );
}

#[test]
fn advisory_inventory_reports_missing_ids_without_blocking_the_ratchet() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    portal(dir, &[("night shift", true, &[])]);
    let manifest = MANIFEST
        .replace(
            "    kind: Thing",
            "    expectedInventory: roster.json\n    kind: Thing",
        )
        .replace(
            "ratchet: {newEntitiesAtLeast: bronze}",
            "ratchet: {advisory: true}",
        );
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    std::fs::write(
        dir.join("roster.json"),
        r#"{"subjects":["thing:night shift","thing:day shift"]}"#,
    )
    .unwrap();
    for flag in ["--update", "--ci"] {
        let (code, v) = report(dir, &[flag]);
        assert_eq!(code, 0, "{v}");
        assert_eq!(
            v["coverage"]["quality"]["missing"],
            serde_json::json!(["thing:day shift"])
        );
        assert_eq!(v["coverage"]["quality"]["observedExpected"], 1);
    }
}

/// `-o standard` describes the manifest: it runs no connector, so a portal whose connector cannot
/// start still gets its STANDARD.md, and a gate flag is refused instead of silently ignored.
#[test]
fn the_standard_comes_from_the_manifest_alone() {
    let dir = std::env::temp_dir().join(format!("seikika-standard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = MANIFEST.replace(
        "package: builtin:git-files, runtime: remote",
        "package: seikika-connector-not-installed, runtime: in-image",
    );
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(&dir)
            .args(["-o", "standard"])
            .args(extra)
            .output()
            .expect("seikika runs")
    };
    let o = run(&[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.starts_with("# Demo: standards\n"), "{text}");
    assert!(text.contains("quality"), "{text}");
    for flag in [
        &["--update"][..],
        &["--ci"],
        &["--fail-on-unknown"],
        &["--accept", "quality"],
        &["--html", "page.html"],
    ] {
        let o = run(&[&["--baseline", "results.json"][..], flag].concat());
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{flag:?} is refused: {stderr}");
        assert!(stderr.contains("runs no gate"), "{flag:?}: {stderr}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_baseline_says_which_entities_moved() {
    // A check that fails as stale lists what --update would change, so nobody reruns the
    // report to find out.
    let dir = std::env::temp_dir().join(format!("seikika-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &["intro"])]);
    assert_eq!(report(&dir, &["--update"]).0, 0);
    portal(&dir, &[("a", true, &[]), ("b", true, &[])]);
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg("report")
        .arg(&dir)
        .args(["--fixtures", "--ci", "--baseline"])
        .arg(dir.join("results.json"))
        .output()
        .expect("seikika runs");
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(
        out.contains("is out of date (--ci): run with --update and commit it\n  ~ quality · thing:a\n  + quality · thing:b\n"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn skipped_entities_stay_out_of_the_baseline() {
    // D01M94WTBR0D754M0GZ3H6W3AVV: an entity a scorecard skips adds no line to the baseline, so
    // two branches that each add one do not conflict there, and adding one never makes it stale.
    let dir = std::env::temp_dir().join(format!("seikika-skipped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[])]);
    let applies = MANIFEST.replace(
        "    levels: [bronze, silver]\n",
        "    levels: [bronze, silver]\n    appliesTo: entity.tested\n",
    );
    std::fs::write(dir.join("seikika.yaml"), &applies).unwrap();
    assert_eq!(report(&dir, &["--update"]).0, 0);
    // An untested thing is out of scope: skipped, and nothing for the baseline to record.
    portal(&dir, &[("a", true, &[]), ("b", false, &[])]);
    std::fs::write(dir.join("seikika.yaml"), &applies).unwrap();
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (0, Some("pass")), "{v}");
    let stored: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("results.json")).unwrap()).unwrap();
    assert!(stored["results"]["quality"].get("thing:b").is_none());
    // A baseline written before the rule, with the skipped row in it, is not stale either.
    let mut old = stored.clone();
    old["results"]["quality"]["thing:b"] = serde_json::json!({"level": "skipped"});
    std::fs::write(
        dir.join("results.json"),
        serde_json::to_string_pretty(&old).unwrap(),
    )
    .unwrap();
    let (code, v) = report(&dir, &["--ci"]);
    assert_eq!((code, v["result"].as_str()), (0, Some("pass")), "{v}");
    // --update drops it.
    let (code, v) = report(&dir, &["--update"]);
    assert_eq!((code, &v["written"]), (0, &true.into()), "{v}");
    let stored: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("results.json")).unwrap()).unwrap();
    assert!(stored["results"]["quality"].get("thing:b").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn against_a_commit_reports_what_this_change_made_worse() {
    // `--against REV` compares with the portal scored at that commit, in a worktree, and writes
    // nothing: no baseline file is needed or created.
    let dir = std::env::temp_dir().join(format!("seikika-against-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    portal(&dir, &[("a", true, &[])]);
    let git = |args: &[&str]| {
        let o = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git runs");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "base"]);
    let against = |rev: &str| {
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["report", ".", "--fixtures", "-o", "json", "--against", rev])
            .args(["--verdict", "verdict.json"])
            .current_dir(&dir)
            .output()
            .expect("seikika runs");
        let v = std::fs::read_to_string(dir.join("verdict.json")).expect("a verdict");
        let v: Value = serde_json::from_str(&v).unwrap();
        (
            o.status.code(),
            v,
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    // Unchanged since HEAD: a pass.
    let (code, v, err) = against("HEAD");
    assert_eq!(
        (code, v["result"].as_str()),
        (Some(0), Some("pass")),
        "{v} {err}"
    );
    // The change breaks a rule and adds an entity below the floor; both are regressions.
    portal(&dir, &[("a", false, &[]), ("b", false, &[])]);
    let (code, v, err) = against("HEAD");
    assert_eq!(
        (code, v["result"].as_str()),
        (Some(1), Some("regressed")),
        "{v} {err}"
    );
    let messages: Vec<&str> = v["regressions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages.len(), 2, "{v}");
    assert!(messages.contains(&"tested now fails"), "{v}");
    assert!(!dir.join("results.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn portal_inventory_binds_an_included_card_and_feeds_the_same_report() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    portal(dir, &[("a", false, &[]), ("extra", true, &[])]);
    let (base, cards) = MANIFEST.split_once("scorecards:").unwrap();
    let manifest = base.replace(
        "name: demo,",
        "name: demo, expectedInventories: {quality: roster.json},",
    ) + r#"include: [quality.yaml]
scorecards:
  - name: checklist
    kind: Thing
    owner: group:maintainers
    levels: [gold]
    ratchet: {advisory: true}
    rules:
      - {name: executed, level: gold, check: "executionGaps.size() == 0", evidence: executionGaps, fix: "Restore coverage."}
"#;
    let write = |s: &str| std::fs::write(dir.join("seikika.yaml"), s).unwrap();
    write(&manifest);
    let configure =
        |s: &str| std::fs::write(dir.join("quality.yaml"), format!("scorecards:{s}")).unwrap();
    configure(cards);
    let run = |roster: &str| {
        std::fs::write(dir.join("roster.json"), roster).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("report")
            .arg(dir)
            .args(["--fixtures", "-o", "json"])
            .output()
            .unwrap();
        let json: Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
        json["scores"]["checklist"]["thing:a"].clone()
    };
    let a = r#"{"subjects":["thing:a"]}"#;
    assert_eq!(run(a)["level"], "gold", "a failing check still ran");
    let gap = |roster: &str, expected: &str| {
        let score = run(roster);
        assert_eq!(score["rules"]["executed"], "fail", "{score}");
        assert!(
            score["evidence"]["executed"][0]
                .as_str()
                .unwrap()
                .contains(expected),
            "{score}"
        );
    };
    gap(
        r#"{"subjects":["thing:a","thing:b"]}"#,
        "quality: 1 missing",
    );
    gap("{}", "quality: inventory unavailable");
    configure(&cards.replace("    rules:", "    appliesTo: entity.tested\n    rules:"));
    gap(a, "1 skipped");
    configure(&cards.replace(
        "check: \"entity.tested\"",
        "check: \"entity.undocumented[0] == 'x'\"",
    ));
    gap(a, "1 unknown");
    configure(cards);
    write(&manifest.replace("expectedInventories: {quality: roster.json},", ""));
    gap(a, "No expected inventory");
    for (binding, message) in [
        ("missing", "unknown scorecard"),
        ("checklist", "cannot observe its own"),
        ("quality", "already declares"),
    ] {
        write(&manifest.replace("quality: roster.json", &format!("{binding}: roster.json")));
        configure(&cards.replace(
            "    kind: Thing",
            "    expectedInventory: roster.json\n    kind: Thing",
        ));
        let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("validate")
            .arg(dir)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(text.contains(message), "{text}");
    }
}

#[test]
fn a_waiver_requires_its_cited_decision_to_exist() {
    let repo = tempfile::tempdir().unwrap();
    let dir = repo.path().join(".seikika");
    portal(&dir, &[("b", false, &[])]);
    let id = "D01M7W5BEAG0000000000000000";
    std::fs::write(dir.join("seikika.yaml"), format!(
        "{MANIFEST}\nwaivers:\n  - {{scorecard: quality, entity: 'thing:b', rule: tested, decision: {id}, reason: Reviewed exception., expires: 2099-12-31}}\n"
    )).unwrap();
    let validate = || {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .arg("validate")
            .arg(&dir)
            .output()
            .unwrap()
    };
    let missing = validate();
    let message = String::from_utf8_lossy(&missing.stdout);
    assert!(
        !missing.status.success()
            && message.contains(id)
            && message.contains("/waivers/0/decision"),
        "{missing:?}"
    );
    let decisions = repo.path().join("docs/decisions");
    std::fs::create_dir_all(&decisions).unwrap();
    std::fs::write(decisions.join(format!("{id}.md")), "decided: 2026-01-01\n").unwrap();
    let present = validate();
    assert!(present.status.success(), "{present:?}");
}

/// `released/results-v0.20.0.json` is what the published 0.20.0 program wrote for this portal.
/// Keep it: a repository upgrades with the baseline it has.
#[test]
fn a_baseline_that_0_20_0_wrote_still_holds() {
    let released = include_str!("released/results-v0.20.0.json");
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let baseline = dir.join("results.json");
    let things = |parts| [("a", true, parts), ("b", true, &[] as &[&str])];
    portal(dir, &things(&["intro", "usage"]));
    std::fs::write(&baseline, released).unwrap();
    assert_eq!(report(dir, &["--ci"]).0, 0);
    // The same results are written the same way, finding keys included.
    std::fs::remove_file(&baseline).unwrap();
    assert_eq!(report(dir, &["--update"]).0, 0);
    assert_eq!(std::fs::read_to_string(&baseline).unwrap(), released);

    portal(dir, &things(&["intro", "usage", "limits"]));
    let (code, verdict) = report(dir, &["--ci"]);
    assert_eq!(code, 1);
    let detail = verdict["regressions"][0]["detail"].to_string();
    assert!(detail.contains("+ limits"), "{detail}");
    assert!(!detail.contains("+ intro"), "{detail}");
}
