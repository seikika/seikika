//! The push model for judgement (D79), end to end through the binary: a portal with a rubric is
//! described (`seikika describe portal`), an agent is briefed (`seikika assess brief`), its
//! assessment file is checked (`seikika assess check`), then pushed to a running server
//! (`seikika assess submit`), where a scorecard reads it as data.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const MANIFEST: &str = r#"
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
tests: [tests/t.test.yaml]
"#;

const ASSESSMENT: &str = r#"apiVersion: seikika.com/assessment/v1
entity: thing:a
rubric: thing-review
subjectHash: "0123456789ab"
assessor: {kind: agent, name: test}
at: "2026-11-20"
verdicts:
  - {criterion: useful, verdict: pass, reason: It does what it says on the tin.}
"#;

fn seikika(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent") // dev mode, no authorization
        .output()
        .expect("seikika runs")
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn portal() -> PathBuf {
    portal_with("brief", MANIFEST)
}

fn portal_with(name: &str, manifest: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("seikika-assess-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["fixtures", "tests", "assessments/thing-review/thing"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    std::fs::write(
        dir.join("fixtures/things.ndjson"),
        r#"{"type": "record", "kind": "thing", "externalId": "thing:a", "data": {"name": "a", "hash": "0123456789ab"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("tests/t.test.yaml"),
        "name: t\nassert:\n  - {name: unassessed, expect: \"score('reviewed', 'thing:a').level == 'none'\"}\n",
    )
    .unwrap();
    dir
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_for(url: &str, id: &str, want: &str) -> Value {
    for _ in 0..100 {
        let o = seikika(&["get", id, "--url", url, "--as", "dev", "-o", "json"]);
        if o.status.success() {
            let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
            if v["fields"]["reviewState"] == want {
                return v;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("{id} never reached reviewState {want}");
}

#[test]
fn describe_brief_check_and_submit() {
    let dir = portal();
    let p = dir.to_str().unwrap();
    stdout(&seikika(&["validate", p]));

    // The model as records, with content hashes.
    let described = stdout(&seikika(&["describe", "portal", p]));
    let kinds: Vec<Value> = described
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect();
    let thing = kinds
        .iter()
        .find(|r| r["externalId"] == "kind:demo/Thing")
        .expect("kind record");
    assert_eq!(thing["data"]["described"], true);
    assert!(
        kinds
            .iter()
            .any(|r| r["externalId"] == "field:demo/Thing.hash" && r["data"]["described"] == true)
    );
    // The core's own connectors are not the portal's, so they aren't described.
    assert!(
        kinds
            .iter()
            .any(|r| r["externalId"] == "connector:demo/things")
    );
    assert!(
        !kinds
            .iter()
            .any(|r| r["externalId"] == "connector:demo/seikika-assessments")
    );

    // The brief names the rubric, the subject hash and where to write the file.
    let brief: Value = serde_json::from_str(&stdout(&seikika(&[
        "assess",
        "brief",
        "thing:a",
        "--portal",
        p,
        "--fixtures",
        "-o",
        "json",
    ])))
    .unwrap();
    assert_eq!(brief["subjectHash"], "0123456789ab");
    let rubric_hash = brief["rubricHash"].as_str().unwrap();
    assert_eq!(rubric_hash.len(), 64);
    assert_eq!(brief["file"], "assessments/thing-review/thing/a.yaml");

    // Before the file exists the entity is missing; a valid file makes it fresh; a bad one fails.
    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(
        check.contains("thing-review: 0 fresh, 0 stale, 1 missing"),
        "{check}"
    );
    let file = dir.join("assessments/thing-review/thing/a.yaml");
    std::fs::write(&file, ASSESSMENT).unwrap();
    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(check.contains("- fresh `thing:a` pass"), "{check}");
    std::fs::write(&file, ASSESSMENT.replace("0123456789ab", "abcdef012345")).unwrap();
    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(check.contains("- stale `thing:a` pass"), "{check}");
    let strict = seikika(&["assess", "check", p, "--fixtures", "--require-fresh"]);
    assert_eq!(strict.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&strict.stdout).contains("- stale `thing:a` pass"));
    std::fs::write(&file, ASSESSMENT).unwrap();
    stdout(&seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--require-fresh",
    ]));
    let bad = dir.join("assessments/thing-review/thing/bad.yaml");
    std::fs::write(&bad, ASSESSMENT.replace("useful", "pretty")).unwrap();
    let o = seikika(&["assess", "check", p, "--fixtures"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("no verdict for criterion useful"));
    std::fs::remove_file(&bad).unwrap();

    let repeated = ASSESSMENT.to_owned()
        + "  - {criterion: useful, verdict: fail, reason: This would contradict the original verdict.}\n";
    std::fs::write(&file, repeated).unwrap();
    let duplicate = seikika(&["assess", "check", p, "--fixtures"]);
    assert_eq!(duplicate.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&duplicate.stdout)
            .contains("duplicate verdict for criterion useful")
    );

    let bound = format!("{ASSESSMENT}rubricHash: \"{rubric_hash}\"\n");
    std::fs::write(&file, &bound).unwrap();
    stdout(&seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--require-fresh",
    ]));
    let path = dir.join("seikika.yaml");
    std::fs::write(
        &path,
        MANIFEST.replace("Is it useful?", "Does it satisfy the new requirement?"),
    )
    .unwrap();
    let changed = seikika(&["assess", "check", p, "--fixtures", "--require-fresh"]);
    assert_eq!(changed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&changed.stdout).contains("- stale `thing:a` pass"));
    std::fs::write(&path, MANIFEST).unwrap();

    // Push it to a running server: the scorecard reads it like any other record.
    let url = format!("http://127.0.0.1:{}", free_port());
    let mut server = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args([
            "serve",
            p,
            "--fixtures",
            "--listen",
            url.trim_start_matches("http://"),
        ])
        .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    wait_for(&url, "thing:a", "missing");
    let submitted = stdout(&seikika(&[
        "assess",
        "submit",
        file.to_str().unwrap(),
        "--portal",
        p,
        "--url",
        &url,
    ]));
    assert!(submitted.starts_with("1 assessment(s)"), "{submitted}");
    wait_for(&url, "thing:a", "fresh");
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}

/// A brief runs only the connectors that supply its entities, through relations too, and several
/// entities share that run. A kind that `--skip` leaves without a supplier is named as the cause.
#[test]
fn a_brief_runs_only_what_supplies_its_entities() {
    let source = std::env::temp_dir().join(format!("seikika-assess-things-{}", std::process::id()));
    let live = MANIFEST
        .replace(
            "  - {name: things, package: builtin:git-files, runtime: remote, records: [thing], freshness: {thing: 1h}}\n",
            r#"  - name: things
    package: builtin:runner
    runtime: in-image
    records: [thing]
    config:
      jobs: [{name: list, command: [cat, THINGS], parse: ndjson, kinds: [thing]}]
  - name: slow
    package: builtin:runner
    runtime: in-image
    records: [thing]
    config:
      jobs: [{name: suite, command: [sh, -c, "touch THINGS.ran"], parse: ndjson, kinds: [thing]}]
"#,
        )
        .replace("tests: [tests/t.test.yaml]\n", "")
        .replace("THINGS", source.to_str().unwrap());
    let dir = portal_with("brief-scope", &live);
    let record = |name: &str| {
        format!(
            r#"{{"type": "record", "kind": "thing", "externalId": "thing:{name}", "data": {{"name": "{name}", "hash": "0123456789ab"}}}}"#
        )
    };
    std::fs::write(&source, format!("{}\n{}\n", record("a"), record("b"))).unwrap();
    let p = dir.to_str().unwrap();
    let brief = |args: &[&str]| {
        seikika(&[&["assess", "brief", "--portal", p, "-o", "json"], args].concat())
    };

    let two = brief(&["thing:a", "thing:b"]);
    let briefs: Value = serde_json::from_str(&stdout(&two)).unwrap();
    assert_eq!(briefs[0]["entity"], "thing:a");
    assert_eq!(briefs[1]["file"], "assessments/thing-review/thing/b.yaml");
    assert_eq!(briefs[0]["facts"]["reviewState"], "missing");
    let said = String::from_utf8_lossy(&two.stderr);
    assert!(said.contains("not running slow, "), "{said}");
    assert!(!source.with_extension("ran").exists());

    let one: Value = serde_json::from_str(&stdout(&brief(&["thing:a"]))).unwrap();
    assert_eq!(one, briefs[0]);

    let skipped = brief(&["thing:a", "--skip", "things"]);
    assert_eq!(skipped.status.code(), Some(2));
    let said = String::from_utf8_lossy(&skipped.stderr);
    assert!(
        said.contains("no entity thing:a: --skip leaves out things, which supplies its kind"),
        "{said}"
    );
    let _ = std::fs::remove_file(&source);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rubric for assessments reviews each first-level assessment once, and never its own reviews,
/// so `assess check` can reach zero missing (docs/design/scorecards-for-scorecards.md §6.1).
#[test]
fn reviews_stop_at_one_level() {
    let manifest = MANIFEST
        .replace(
            "      subjectHash: {type: string}\n",
            "      subjectHash: {type: string}\n      rubric: {type: string}\n      hash: {type: string}\n      entity: {type: string}\n",
        )
        .replace(
            "'verdict': record.verdict}",
            "'verdict': record.verdict, 'rubric': record.rubric, 'hash': record.hash, 'entity': record.entity}",
        )
        .replace("relations: {assesses: \"[record.entity]\"}", "relations: {assesses: \"record.entity.startsWith('thing:') ? [record.entity] : []\"}")
        .replace(
            "tests: [",
            "  - name: assessment-review\n    kind: Assessment\n    criteria:\n      - {name: supported, question: Is it supported?}\ntests: [",
        );
    let dir = portal_with("review", &manifest);
    let p = dir.to_str().unwrap();
    let first = "assessment:thing-review/thing:a";
    let review = "assessment:assessment-review/assessment:thing-review/thing:a";
    let record = |id: &str, entity: &str, rubric: &str, hash: &str| {
        format!(
            r#"{{"type": "record", "kind": "assessment", "externalId": "{id}", "data": {{"entity": "{entity}", "rubric": "{rubric}", "subjectHash": "0123456789ab", "verdict": "pass", "hash": "{hash}"}}}}"#
        )
    };
    std::fs::write(
        dir.join("fixtures/seikika-assessments.ndjson"),
        [
            record(first, "thing:a", "thing-review", "aaaaaaaaaaaa"),
            record(review, first, "assessment-review", "bbbbbbbbbbbb"),
        ]
        .join("\n"),
    )
    .unwrap();
    stdout(&seikika(&["validate", p]));

    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(
        check.contains("assessment-review: 0 fresh, 0 stale, 1 missing"),
        "{check}"
    );
    let queue = stdout(&seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--queue",
        "--rubric",
        "assessment-review",
        "-o",
        "json",
    ]));
    let queue: Value = serde_json::from_str(&queue).unwrap();
    let row = &queue["queue"][0];
    assert_eq!(row["entity"], first);
    assert_eq!(row["assessedEntity"], "thing:a");
    assert!(row.get("brief").is_none());
    let file = dir.join("assessments/assessment-review/assessment/thing-review/thing/a.yaml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        format!(
            "apiVersion: seikika.com/assessment/v1\nentity: {first}\nrubric: assessment-review\n\
             subjectHash: \"aaaaaaaaaaaa\"\nassessor: {{kind: agent, name: reviewer}}\nat: \"2026-11-25\"\n\
             verdicts:\n  - {{criterion: supported, verdict: pass, reason: It cites the tin.}}\n"
        ),
    )
    .unwrap();

    // The review is not itself a subject of the rubric that made it.
    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(
        check.contains("assessment-review: 1 fresh, 0 stale, 0 missing"),
        "{check}"
    );
    let o = seikika(&["assess", "brief", review, "--portal", p, "--fixtures"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("does not review its own assessments"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );

    // An original with a passing assessment can still need its review repaired.
    let original = dir.join("assessments/moved-original.yaml");
    std::fs::write(&original, ASSESSMENT).unwrap();
    let failing = std::fs::read_to_string(&file)
        .unwrap()
        .replace("verdict: pass", "verdict: fail");
    std::fs::write(&file, &failing).unwrap();
    let queue_args = [
        "assess",
        "check",
        p,
        "--fixtures",
        "--queue",
        "--rubric",
        "assessment-review",
        "--with-briefs",
        "--with-primary-briefs",
        "--share-rubrics",
        "-o",
        "json",
    ];
    let queue = stdout(&seikika(&queue_args));
    let queue: Value = serde_json::from_str(&queue).unwrap();
    let row = &queue["queue"][0];
    assert_eq!(row["action"], "repair");
    assert_eq!(row["primaryBrief"]["entity"], "thing:a");
    assert_eq!(row["primaryBrief"]["subjectHash"], "0123456789ab");
    assert_eq!(
        row["primaryBrief"]["file"],
        "assessments/moved-original.yaml"
    );
    assert_eq!(row["primaryRubric"], "thing-review");
    assert_eq!(
        row["primaryBrief"]["recordedAssessment"],
        serde_json::json!({"state":"fresh","subjectHash":"0123456789ab","rubricHash":null})
    );
    assert_eq!(queue["rubrics"]["thing-review"]["name"], "thing-review");
    assert_eq!(
        queue["rubrics"]["assessment-review"]["name"],
        "assessment-review"
    );
    assert!(row["primaryBrief"].get("rubric").is_none());
    std::fs::write(
        &original,
        ASSESSMENT.replace("0123456789ab", "999999999999"),
    )
    .unwrap();
    let stale: Value = serde_json::from_str(&stdout(&seikika(&queue_args))).unwrap();
    let brief = &stale["queue"][0]["primaryBrief"];
    assert_eq!(brief["subjectHash"], "0123456789ab");
    assert_eq!(
        brief["recordedAssessment"],
        serde_json::json!({"state":"stale","subjectHash":"999999999999","rubricHash":null})
    );
    std::fs::write(&file, failing.replace("verdict: fail", "verdict: unsure")).unwrap();
    let evidence: Value = serde_json::from_str(&stdout(&seikika(&queue_args))).unwrap();
    let row = &evidence["queue"][0];
    assert_eq!(row["action"], "collect-evidence");
    assert_eq!(row["primaryRubric"], "thing-review");
    assert_eq!(row["primaryBrief"], stale["queue"][0]["primaryBrief"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rubric_usage_requires_a_valid_unambiguous_assessment() {
    let dir = portal_with("rubric-usage", MANIFEST);
    let assessments = dir.join("assessments");
    let path = assessments.join("a.yaml");
    // (committed uses, uses of the current rubric)
    let count = || {
        let output = stdout(&seikika(&["describe", "portal", dir.to_str().unwrap()]));
        let data = output
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["externalId"] == "rubric:demo/thing-review")
            .unwrap()["data"]
            .clone();
        (
            data["assessments"].as_u64().unwrap(),
            data["currentAssessments"].as_u64().unwrap(),
        )
    };

    std::fs::write(&path, ASSESSMENT).unwrap();
    assert_eq!(count(), (1, 1));

    let duplicate = assessments.join("duplicate.yaml");
    std::fs::write(&duplicate, ASSESSMENT).unwrap();
    assert_eq!(count(), (0, 0));
    std::fs::remove_file(duplicate).unwrap();

    // An assessment of an older rubric is still a use, and a re-assessment the next refresh pays
    // for, but it says nothing about how the current criteria behave (D01M8Y571ZWW2ETYM027VJ8N5AX).
    let stale = format!("{ASSESSMENT}rubricHash: \"{}\"\n", "0".repeat(64));
    std::fs::write(&path, stale).unwrap();
    assert_eq!(count(), (1, 0));

    std::fs::write(
        &path,
        ASSESSMENT.replace("criterion: useful", "criterion: typo"),
    )
    .unwrap();
    assert_eq!(count(), (0, 0));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rubric_examples_not_real_verdicts_supply_the_decision_boundary() {
    let dir = portal_with("rubric-boundary", MANIFEST);
    let assessments = dir.join("assessments");
    let describe = || {
        let output = stdout(&seikika(&["describe", "portal", dir.to_str().unwrap()]));
        output
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["externalId"] == "rubric:demo/thing-review")
            .unwrap()["data"]
            .clone()
    };
    // Real subjects that pass and fail don't show the boundary: only the rubric's fixtures do.
    for (name, verdict) in [("a", "pass"), ("b", "fail"), ("c", "unsure")] {
        let body = ASSESSMENT
            .replace("thing:a", &format!("thing:{name}"))
            .replace("verdict: pass", &format!("verdict: {verdict}"));
        std::fs::write(assessments.join(format!("{name}.yaml")), body).unwrap();
    }
    let rubric_hash = || {
        let brief = stdout(&seikika(&[
            "assess",
            "brief",
            "thing:a",
            "--portal",
            dir.to_str().unwrap(),
            "--fixtures",
            "-o",
            "json",
        ]));
        serde_json::from_str::<Value>(&brief).unwrap()["rubricHash"].clone()
    };
    let before = describe();
    let hash_before = rubric_hash();
    assert!(hash_before.is_string(), "{hash_before}");
    assert_eq!(before["oneSided"], serde_json::json!(["useful"]));
    assert_eq!(before["assessments"], serde_json::json!(3));

    let criterion = "      - {name: useful, question: Is it useful?}";
    let with = |examples: &str| {
        std::fs::write(
            dir.join("seikika.yaml"),
            MANIFEST.replace(
                criterion,
                &format!("      - name: useful\n        question: Is it useful?\n        examples:\n{examples}"),
            ),
        )
        .unwrap();
    };
    with("          - {verdict: pass, case: It does what its description says.}\n");
    assert_eq!(describe()["oneSided"], serde_json::json!(["useful"]));
    with(
        "          - {verdict: pass, case: It does what its description says.}\n          - {verdict: fail, case: \"  \"}\n",
    );
    let blank = seikika(&["validate", dir.to_str().unwrap()]);
    assert!(!blank.status.success(), "a blank case is no fixture");
    let report = String::from_utf8_lossy(&blank.stdout).into_owned()
        + &String::from_utf8_lossy(&blank.stderr);
    assert!(report.contains("examples/1/case"), "{report}");
    // Tokens on both sides are not fixtures: a case needs 8 words and a reason 3.
    with(
        "          - {verdict: pass, case: good, reason: ok}\n          - {verdict: fail, case: bad, reason: no}\n",
    );
    assert_eq!(describe()["oneSided"], serde_json::json!(["useful"]));
    with(
        "          - {verdict: pass, case: It does what its description says for every caller., reason: It meets its description.}\n          - {verdict: fail, case: It duplicates another thing that already does the same job., reason: Nothing new is offered.}\n",
    );
    let after = describe();
    assert_eq!(after["oneSided"], serde_json::json!([]));
    // Calibration fixtures don't change what a verdict answers, so assessments stay current.
    assert_eq!(rubric_hash(), hash_before);
    // Assessors see where the line is.
    let brief = stdout(&seikika(&[
        "assess",
        "brief",
        "thing:a",
        "--portal",
        dir.to_str().unwrap(),
        "--fixtures",
    ]));
    assert!(
        brief.contains("  Passes: It does what its description says for every caller. (It meets its description.)\n"),
        "{brief}"
    );
    assert!(
        brief.contains(
            "  Fails: It duplicates another thing that already does the same job. (Nothing new is offered.)\n"
        ),
        "{brief}"
    );
    assert_eq!(after["assessments"], serde_json::json!(3));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn kind_coverage_requires_a_lookup_in_a_passing_assertion() {
    let dir = portal_with("kind-coverage", MANIFEST);
    let tests = dir.join("tests/t.test.yaml");
    let tested = |expression| {
        let fixture =
            format!("name: t\nassert:\n  - name: coverage\n    expect: >-\n      {expression}\n");
        std::fs::write(&tests, fixture).unwrap();
        let output = stdout(&seikika(&["describe", "portal", dir.to_str().unwrap()]));
        output
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["externalId"] == "kind:demo/Thing")
            .unwrap()["data"]["tested"]
            .as_bool()
            .unwrap()
    };
    assert!(!tested("'thing:a' == 'thing:a'"));
    assert!(!tested("true || entity('thing:a').title == 'a'"));
    assert!(!tested("entity('thing:a').title == 'wrong'"));
    assert!(tested("entity('thing:a').title == 'a'"));
    assert!(tested("score('reviewed', 'thing:a').level == 'none'"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn scoped_queue_explains_versions_and_binds_briefs_to_existing_files() {
    use sha2::{Digest, Sha256};

    let root = portal_with("queue", MANIFEST);
    let p = root.to_str().unwrap();
    let path = root.join("assessments/previous-layout.yml");
    std::fs::write(
        &path,
        format!(
            "{}rubricHash: \"{}\"\ncontributors: [review-partner]\n",
            ASSESSMENT.replace("0123456789ab", "000000000000"),
            "0".repeat(64)
        ),
    )
    .unwrap();
    let record_path = root.join("run.json");
    let output = seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--rubric",
        "thing-review",
        "--entity",
        "thing:a",
        "--queue",
        "--action",
        "assess",
        "--with-briefs",
        "--run-manifest",
        record_path.to_str().unwrap(),
        "-o",
        "json",
    ]);
    let body: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(body["totalPending"], 1);
    assert_eq!(body["pendingByAction"]["assess"], 1);
    let row = &body["queue"][0];
    assert_eq!(row["state"], "stale");
    assert_eq!(
        row["reasons"],
        serde_json::json!(["subject-changed", "rubric-changed"])
    );
    assert_eq!(row["versions"]["subject"]["field"], "hash");
    assert_eq!(row["versions"]["subject"]["current"], "0123456789ab");
    assert_eq!(row["versions"]["subject"]["recorded"], "000000000000");
    assert_eq!(row["assessmentPath"], "assessments/previous-layout.yml");
    assert_eq!(row["recordedAssessor"], "test");
    assert_eq!(
        row["recordedContributors"],
        serde_json::json!(["review-partner"])
    );
    assert_eq!(row["brief"]["file"], row["assessmentPath"]);
    let markdown = seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--queue",
        "--entity",
        "thing:a",
    ]);
    assert!(stdout(&markdown).contains("Recorded assessor test with contributors review-partner."));
    let record: Value = serde_json::from_slice(&std::fs::read(record_path).unwrap()).unwrap();
    assert_eq!(record["connectors"]["things"]["status"], "fixture");
    assert_eq!(record["scope"]["action"], "assess");
    assert_eq!(record["exitCode"], 0);
    assert!(record.get("campaignProgress").is_none());
    let total = record["elapsedMs"].as_u64().unwrap();
    let phases = &record["phaseElapsedMs"];
    let sum: u64 = [
        "setupAndCollection",
        "derive",
        "check",
        "render",
        "prepareManifest",
    ]
    .into_iter()
    .map(|phase| phases[phase].as_u64().unwrap())
    .sum();
    assert!((sum..=sum + 4).contains(&total));
    assert_eq!(
        record["outputSha256"],
        Sha256::digest(&output.stdout)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    for key in [
        "manifestSha256",
        "inputsSha256",
        "parsedAssessmentFilesSha256",
        "binarySha256",
    ] {
        assert_eq!(record[key].as_str().unwrap().len(), 64, "{key}");
    }
    // A presentation filter cannot hide a stale assessment from the configured gate.
    let output = seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--queue",
        "--action",
        "repair",
        "--require-fresh",
        "-o",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(body["totalPending"], 0);
    assert_eq!(body["pendingByAction"]["assess"], 1);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn campaign_progress_covers_selected_subjects_before_queue_filters() {
    let manifest = MANIFEST.replace("entity.reviewState == 'fresh'", "entity.title == 'a'")
        + "\ncampaigns:\n  - name: reviewed-things\n    title: Reviewed things\n    owner: group:maintainers\n    includes: [{scorecard: reviewed, atLeast: bronze}]\n";
    let root = portal_with("campaign-progress", &manifest);
    let fixtures = root.join("fixtures/things.ndjson");
    let entities = ["a", "b", "c", "d"].map(|name| {
        serde_json::json!({
            "type": "record", "kind": "thing", "externalId": format!("thing:{name}"),
            "data": {"name": name, "hash": "0123456789ab"}
        })
        .to_string()
    });
    std::fs::write(fixtures, entities.join("\n")).unwrap();
    let campaign = [
        "assess",
        "check",
        root.to_str().unwrap(),
        "--fixtures",
        "--queue",
        "--campaign",
        "reviewed-things",
    ];
    let selection = [
        "--entity", "thing:a", "--entity", "thing:b", "--entity", "thing:c", "--limit", "1",
    ];
    let base = [campaign.as_slice(), selection.as_slice()].concat();
    let queue = |action| {
        let output = seikika(&[base.as_slice(), &["--action", action, "-o", "json"]].concat());
        serde_json::from_str::<Value>(&stdout(&output)).unwrap()
    };
    let record = root.join("campaign-run.json");
    let args = [
        base.as_slice(),
        &[
            "--action",
            "assess",
            "--run-manifest",
            record.to_str().unwrap(),
            "-o",
            "json",
        ],
    ]
    .concat();
    let limited: Value = serde_json::from_str(&stdout(&seikika(&args))).unwrap();
    assert_eq!(limited["totalPending"], 2);
    assert_eq!(limited["returned"], 1);
    assert_eq!(
        limited["campaignProgress"],
        serde_json::json!({
            "selected": {"inScope": 3, "meeting": 1, "meetingEntities": ["thing:a"]},
            "overall": {"inScope": 4, "meeting": 1}
        })
    );
    let filtered = queue("repair");
    assert_eq!(filtered["returned"], 0);
    assert_eq!(filtered["campaignProgress"], limited["campaignProgress"]);
    let run: Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    assert_eq!(run["campaignProgress"], limited["campaignProgress"]);
    let gated = seikika(
        &[
            base.as_slice(),
            &[
                "--require-meets",
                "--action",
                "repair",
                "--run-manifest",
                record.to_str().unwrap(),
                "-o",
                "json",
            ],
        ]
        .concat(),
    );
    assert_eq!(gated.status.code(), Some(1));
    let mut expected = filtered;
    expected["campaignProgress"]["meetsGate"] = serde_json::json!({
        "passed": false, "emptyScope": false, "belowMeets": 2, "unmatched": 0
    });
    assert_eq!(
        serde_json::from_slice::<Value>(&gated.stdout).unwrap(),
        expected
    );
    let run: Value = serde_json::from_slice(&std::fs::read(record).unwrap()).unwrap();
    assert_eq!(run["exitCode"], 1);
    assert_eq!(run["scope"]["requireMeets"], true);
    assert_eq!(run["campaignProgress"], expected["campaignProgress"]);
    let passing = seikika(
        &[
            campaign.as_slice(),
            &["--require-meets", "--entity", "thing:a"],
        ]
        .concat(),
    );
    assert!(stdout(&passing).contains("Campaign meeting 1/1"));
    assert!(stdout(&passing).contains("Meets gate passed."));
    let gated_markdown =
        seikika(&[base.as_slice(), &["--require-meets", "--action", "repair"]].concat());
    assert_eq!(gated_markdown.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&gated_markdown.stdout)
            .contains("Meets gate failed. 2 below Meets, 0 without an applicable rubric.")
    );
    assert!(
        stdout(&seikika(&base))
            .contains("Campaign meeting 1/3 in the selected scope and 1/4 overall.")
    );
    let unscoped = seikika(&[campaign.as_slice(), &["-o", "json"]].concat());
    let unscoped: Value = serde_json::from_str(&stdout(&unscoped)).unwrap();
    assert_eq!(unscoped["campaignProgress"]["selected"]["inScope"], 4);
    assert!(
        unscoped["campaignProgress"]["selected"]
            .get("meetingEntities")
            .is_none()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn campaign_meets_gate_rejects_empty_and_unmatched_scopes() {
    let manifest = MANIFEST
        .replace("entity.reviewState == 'fresh'", "true")
        .replace(
            "      title: {type:",
            "      rubric: {type: string}\n      title: {type:",
        )
        .replace(
            "'title': record.name,",
            "'rubric': record.rubric, 'title': record.name,",
        )
        + "\ncampaigns:\n  - name: reviewed-things\n    title: Reviewed things\n    owner: group:maintainers\n    includes: [{scorecard: reviewed, atLeast: bronze}]\n";
    let root = portal_with("campaign-meets-empty", &manifest);
    let fixtures = root.join("fixtures/things.ndjson");
    std::fs::write(
        &fixtures,
        r#"{"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a","hash":"0123456789ab","rubric":"thing-review"}}"#,
    )
    .unwrap();
    let base = ["assess", "check", root.to_str().unwrap(), "--fixtures"];
    let scope = ["--queue", "--campaign", "reviewed-things", "-o", "json"];
    let gate = [base.as_slice(), scope.as_slice(), &["--require-meets"]].concat();
    let unmatched = seikika(&gate);
    assert_eq!(unmatched.status.code(), Some(1));
    let output: Value = serde_json::from_slice(&unmatched.stdout).unwrap();
    assert_eq!(
        output["unmatchedCampaignEntities"],
        serde_json::json!(["thing:a"])
    );
    assert_eq!(output["campaignProgress"]["overall"]["meeting"], 1);
    assert_eq!(
        output["campaignProgress"]["meetsGate"],
        serde_json::json!({"passed": false, "emptyScope": false, "belowMeets": 0, "unmatched": 1})
    );
    std::fs::write(fixtures, "").unwrap();
    let empty = seikika(&gate);
    assert_eq!(empty.status.code(), Some(1));
    let output: Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert_eq!(output["campaignProgress"]["overall"]["inScope"], 0);
    assert_eq!(
        output["campaignProgress"]["meetsGate"],
        serde_json::json!({"passed": false, "emptyScope": true, "belowMeets": 0, "unmatched": 0})
    );
    for args in [
        &["--queue", "--require-meets"][..],
        &["--campaign", "reviewed-things", "--require-meets"],
    ] {
        let unscoped = seikika(&[base.as_slice(), args].concat());
        assert_eq!(unscoped.status.code(), Some(2));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn shared_queue_rubrics_reconstruct_complete_briefs() {
    let alternate = "  - name: alternate\n    kind: Thing\n    criteria:\n      - {name: clear, question: Is it clear?}\n";
    let manifest = MANIFEST.replace(
        "tests: [tests/t.test.yaml]",
        &format!("{alternate}tests: [tests/t.test.yaml]"),
    );
    let root = portal_with("shared-rubrics", &manifest);
    let fixtures = root.join("fixtures/things.ndjson");
    let original = std::fs::read_to_string(&fixtures).unwrap();
    let other = original
        .replace("thing:a", "thing:b")
        .replace("\"a\"", "\"b\"");
    std::fs::write(&fixtures, format!("{original}\n{other}\n")).unwrap();
    let portal = root.to_str().unwrap();
    let args = [
        "assess",
        "check",
        portal,
        "--fixtures",
        "--queue",
        "--with-briefs",
        "-o",
        "json",
    ];
    let full = seikika(&args);
    let record = root.join("run.json");
    let compact = seikika(
        &[
            args.as_slice(),
            &[
                "--share-rubrics",
                "--run-manifest",
                record.to_str().unwrap(),
            ],
        ]
        .concat(),
    );
    let full: Value = serde_json::from_str(&stdout(&full)).unwrap();
    let mut compact: Value = serde_json::from_str(&stdout(&compact)).unwrap();
    let rubrics = compact.as_object_mut().unwrap().remove("rubrics").unwrap();
    assert_eq!(rubrics.as_object().unwrap().len(), 2);
    let rows = compact["queue"].as_array_mut().unwrap();
    assert_eq!(rows.len(), 4);
    for row in rows {
        let name = row["rubric"].as_str().unwrap();
        assert!(row["brief"].get("rubric").is_none());
        row["brief"]["rubric"] = rubrics[name].clone();
    }
    assert_eq!(compact, full);
    let record: Value = serde_json::from_slice(&std::fs::read(record).unwrap()).unwrap();
    assert_eq!(record["scope"]["shareRubrics"], true);
    let wrong_format = seikika(&[
        "assess",
        "check",
        "nonexistent-portal",
        "--queue",
        "--with-briefs",
        "--share-rubrics",
    ]);
    assert_eq!(wrong_format.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong_format.stderr).contains("requires JSON output"));
    let missing_briefs = seikika(&[
        "assess",
        "check",
        portal,
        "--queue",
        "--share-rubrics",
        "-o",
        "json",
    ]);
    assert_eq!(missing_briefs.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_briefs.stderr).contains("--with-briefs"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_cohort_file_replays_the_explicit_scope_and_rejects_empty_input() {
    let root = portal_with("cohort-file", MANIFEST);
    let portal = root.to_str().unwrap();
    let cohort = root.join("cohort.txt");
    std::fs::write(&cohort, "# Frozen cohort\n\n thing:a \nthing:a\n").unwrap();
    let file = cohort.to_str().unwrap();
    let explicit = seikika(&[
        "assess",
        "check",
        portal,
        "--fixtures",
        "--queue",
        "--entity",
        "thing:a",
        "-o",
        "json",
    ]);
    let selected = seikika(&[
        "assess",
        "check",
        portal,
        "--fixtures",
        "--queue",
        "--entity-file",
        file,
        "-o",
        "json",
    ]);
    assert_eq!(stdout(&explicit), stdout(&selected));
    std::fs::write(&cohort, "# No selected subjects\n").unwrap();
    let invalid = seikika(&[
        "assess",
        "check",
        "nonexistent-portal",
        "--entity-file",
        file,
    ]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&invalid.stderr).contains("contains no assessment subject IDs")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn connector_fixture_count_uses_records_that_survive_ingest() {
    let manifest = MANIFEST.replace("records: [thing]", "records: [thing, extra]");
    let root = portal_with("fixture-record-count", &manifest);
    let fixture = root.join("fixtures/things.ndjson");
    let original = std::fs::read_to_string(&fixture).unwrap();
    let deleted = r#"{"type":"delete","kind":"thing","externalId":"thing:a"}"#;
    let coverage = || {
        let output = seikika(&["describe", "portal", root.to_str().unwrap()]);
        stdout(&output)
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|row| row["externalId"] == "connector:demo/things")
            .unwrap()["data"]
            .clone()
    };
    std::fs::write(&fixture, format!("{original}\n{original}\n")).unwrap();
    let partial = coverage();
    assert_eq!(partial["fixtureRecords"], 1);
    assert_eq!(partial["withoutFixtures"], serde_json::json!(["extra"]));
    let extra = original
        .replace(r#""thing""#, r#""extra""#)
        .replace("thing:a", "extra:a");
    std::fs::write(&fixture, format!("{original}\n{extra}\n")).unwrap();
    assert_eq!(coverage()["withoutFixtures"], serde_json::json!([]));
    std::fs::write(&fixture, format!("{original}\n{deleted}\n")).unwrap();
    let empty = coverage();
    assert_eq!(empty["fixtureRecords"], 0);
    assert_eq!(
        empty["withoutFixtures"],
        serde_json::json!(["thing", "extra"])
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_work_queue_shows_current_finding_reasons_and_omits_stale_details() {
    let root = portal_with("queue-findings", MANIFEST);
    let portal = root.to_str().unwrap();
    let assessment = root.join("assessments/thing-review/thing/a.yaml");
    let failing = ASSESSMENT.replace(
        "verdict: pass, reason: It does what it says on the tin.",
        "verdict: fail, reason: Evidence is missing., suggestion: Add a source reference.",
    );
    let inspect = || {
        let result = seikika(&[
            "assess",
            "check",
            portal,
            "--fixtures",
            "--queue",
            "-o",
            "json",
        ]);
        serde_json::from_str::<Value>(&stdout(&result)).unwrap()
    };
    std::fs::write(&assessment, &failing).unwrap();
    let fresh = inspect();
    assert_eq!(
        fresh["queue"][0]["findings"][0],
        serde_json::json!({
            "criterion":"useful", "verdict":"fail", "reason":"Evidence is missing.",
            "suggestion":"Add a source reference.", "citationMissing":false
        })
    );
    std::fs::write(&assessment, failing.replace("0123456789ab", "000000000000")).unwrap();
    let stale = inspect();
    assert_eq!(stale["queue"][0]["state"], "stale");
    assert!(stale["queue"][0].get("findings").is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_focused_portal_can_brief_and_validate_a_shared_strict_rubric() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("focused");
    let shared = temp.path().join("shared");
    std::fs::create_dir_all(root.join("fixtures")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::create_dir_all(shared.join("thing")).unwrap();
    let manifest = MANIFEST
        .replace(
            r#"seikika: "0.1"}"#,
            r#"seikika: "0.1", assessmentDirectories: {thing-review: ../shared}}"#,
        )
        .replace(
            "kind: Thing\n    criteria:",
            "kind: Thing\n    requireRubricHash: true\n    criteria:",
        );
    std::fs::write(root.join("seikika.yaml"), manifest).unwrap();
    std::fs::write(root.join("tests/t.test.yaml"), "name: t\nassert: []\n").unwrap();
    std::fs::write(root.join("fixtures/things.ndjson"),
        r#"{"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a","hash":"0123456789ab"}}"#).unwrap();
    let p = root.to_str().unwrap();
    let brief: Value = serde_json::from_str(&stdout(&seikika(&[
        "assess",
        "brief",
        "thing:a",
        "--rubric",
        "thing-review",
        "--fixtures",
        "--portal",
        p,
        "-o",
        "json",
    ])))
    .unwrap();
    assert_eq!(brief["file"], "../shared/thing/a.yaml");
    let path = root.join(brief["file"].as_str().unwrap());
    let state = || {
        let out = stdout(&seikika(&[
            "assess",
            "check",
            p,
            "--fixtures",
            "-o",
            "json",
        ]));
        serde_json::from_str::<Value>(&out).unwrap()["rubrics"]["thing-review"][0].clone()
    };
    assert_eq!(state()["state"], "missing");
    std::fs::write(&path, ASSESSMENT).unwrap();
    assert_eq!(state()["state"], "stale");
    let current = format!("{ASSESSMENT}\nrubricHash: {}\n", brief["rubricHash"]);
    std::fs::write(&path, current).unwrap();
    let row = state();
    assert_eq!(row["state"], "fresh");
    assert_eq!(row["verdict"], "pass");
}

/// Run `seikika lifecycle plan` through the same binary used by local hooks and CI.
#[test]
fn lifecycle_reuses_each_judgment_across_moments_and_uses_staged_evidence() {
    let manifest = MANIFEST.replace("    criteria:", "    lifecycle: {pre-edit: advisory, draft: advisory, pre-commit: required, pre-pr: required, ci: required, audit: advisory}\n    criteria:")
        .replace("- {name: useful, question: Is it useful?}", "- {name: useful, question: Is the purpose clear?, evidenceFields: [title]}\n      - {name: example, question: Does the example work?, evidenceFields: [hash]}");
    let manifest = manifest
        .replace("    levels:", "    lifecycle: {ci: required}\n    levels:")
        .replace("entity.reviewState == 'fresh'", "entity.title != ''");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir(root.join("fixtures")).unwrap();
    std::fs::create_dir(root.join("assessments")).unwrap();
    std::fs::write(
        root.join("seikika.yaml"),
        manifest.replace("tests: [tests/t.test.yaml]", ""),
    )
    .unwrap();
    let facts = |hash: &str| {
        std::fs::write(root.join("fixtures/things.ndjson"), serde_json::json!({"type":"record","kind":"thing","externalId":"thing:a","data":{"name":"a","title":"Page purpose","hash":hash}}).to_string()).unwrap()
    };
    facts("0123456789ab");
    let cmd = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_seikika"));
        if args.contains(&"pre-commit") {
            command.env("GIT_INDEX_FILE", ".git/index");
        }
        command.current_dir(root).args(args).output().unwrap()
    };
    let plan = |at: &str, code: i32| {
        let out = cmd(&[
            "lifecycle",
            "plan",
            "--at",
            at,
            "--fixtures",
            "-o",
            "json",
            "--web",
            "web",
        ]);
        assert_eq!(
            out.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let web: Value =
            serde_json::from_slice(&std::fs::read(root.join("web/report.json")).unwrap()).unwrap();
        assert_eq!(web["lifecycle"], v);
        v
    };
    let brief = || -> Value {
        serde_json::from_slice(
            &cmd(&[
                "assess",
                "brief",
                "thing:a",
                "--portal",
                ".",
                "--fixtures",
                "-o",
                "json",
            ])
            .stdout,
        )
        .unwrap()
    };
    assert_eq!(plan("pre-edit", 0)["obligations"][0]["state"], "due");
    let readable = stdout(&cmd(&[
        "assess",
        "brief",
        "thing:a",
        "--portal",
        ".",
        "--fixtures",
    ]));
    assert!(readable.contains("Evidence fields: title"));
    assert!(readable.contains("Keep unchanged verdict rows"));
    std::fs::write(root.join("assessments/unrelated.yaml"), "[").unwrap();
    let b = brief();
    let mut doc: Value = serde_norway::from_str(b["template"].as_str().unwrap()).unwrap();
    doc["at"] = "2026-12-01".into();
    for row in doc["verdicts"].as_array_mut().unwrap() {
        row["reason"] = "Verified against the example fixture.".into()
    }
    let save =
        |doc: &Value| std::fs::write(root.join("assessments/page.json"), doc.to_string()).unwrap();
    save(&doc);
    for stage in ["draft", "pre-pr", "ci", "audit"] {
        let result = plan(stage, 0);
        assert!(
            result["obligations"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["state"] == "current")
        );
    }
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(root)
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    git(&["init", "-q"]);
    assert_eq!(
        cmd(&[
            "lifecycle",
            "plan",
            "--at",
            "ci",
            "--materialized-tree",
            "bogus",
            "--fixtures"
        ])
        .status
        .code(),
        Some(2)
    );
    git(&["add", "fixtures", "assessments", "seikika.yaml"]);
    facts("0123456789ac");
    assert_eq!(plan("pre-commit", 0)["obligations"][1]["state"], "current");
    git(&["add", "fixtures"]);
    let indexed = plan("pre-commit", 1);
    assert_eq!(indexed["obligations"][0]["state"], "current");
    assert_eq!(indexed["obligations"][1]["state"], "due");
    let audit = plan("audit", 0);
    assert_eq!(audit["obligations"][1]["state"], "due");
    assert_eq!(plan("ci", 1)["obligations"][1]["recordedVerdict"], "pass");
    std::fs::remove_file(root.join("assessments/unrelated.yaml")).unwrap();
    assert!(
        !cmd(&["assess", "check", ".", "--fixtures", "--require-fresh"])
            .status
            .success()
    );
    let renewed = brief();
    doc["verdicts"][1]["inputHash"] = renewed["rubric"]["criteria"][1]["inputHash"].clone();
    doc["verdicts"][1]["verdict"] = "fail".into();
    doc["verdicts"][1]["suggestion"] = "Repair the example command.".into();
    save(&doc);
    let failed = plan("ci", 1);
    assert_eq!(failed["obligations"][1]["state"], "current");
    assert_eq!(failed["obligations"][1]["recordedVerdict"], "fail");
    doc["verdicts"][1]["verdict"] = "pass".into();
    save(&doc);
    assert!(
        cmd(&["assess", "check", ".", "--fixtures", "--require-fresh"])
            .status
            .success()
    );
    let passing = plan("ci", 0);
    assert_eq!(passing["blocked"], false);
    assert_eq!(passing["checks"][0]["outcome"], "pass");
    doc["verdicts"][0]
        .as_object_mut()
        .unwrap()
        .remove("inputHash");
    save(&doc);
    assert_eq!(plan("ci", 1)["obligations"][0]["state"], "due");
    std::fs::write(root.join("fixtures/things.ndjson"), "").unwrap();
    assert_eq!(plan("ci", 1)["missingScopes"][0]["rubric"], "thing-review");
}

/// Runs `seikika assess refresh thing:a --portal <dir> --fixtures --by tester` on a missing, an
/// unattributed, a stale and a current assessment.
#[test]
fn refresh_repins_a_stale_assessment_and_records_who_checked_it() {
    let dir = portal_with("refresh", MANIFEST);
    let file = dir.join("assessments/thing-review/thing/a.yaml");
    let p = dir.to_str().unwrap();
    let refresh = |by: &str| {
        seikika(&[
            "assess",
            "refresh",
            "thing:a",
            "--portal",
            p,
            "--fixtures",
            "--by",
            by,
        ])
    };

    let missing = refresh("tester");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no assessment at"));

    std::fs::write(&file, ASSESSMENT.replace("0123456789ab", "ffffffffffff")).unwrap();
    assert!(
        !refresh(" ").status.success(),
        "a refresh must name who checked"
    );
    let out = stdout(&refresh("tester"));
    assert!(out.contains("verdicts unchanged"), "{out}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("subjectHash: 0123456789ab\nrubricHash: "),
        "{text}"
    );
    assert!(text.contains("contributors: [tester]\nat: "), "{text}");
    assert!(text.contains("criterion: useful, verdict: pass"), "{text}");
    let check = stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    assert!(check.contains("fresh `thing:a`"), "{check}");
    assert!(stdout(&refresh("tester")).contains("already current"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_current_assessment_must_quote_what_is_there() {
    let dir = portal_with(
        "quotes",
        &MANIFEST.replace(
            "  - name: thing-review\n    kind: Thing\n",
            "  - name: thing-review\n    kind: Thing\n    requireQuotes: true\n",
        ),
    );
    // Evidence is relative to the fixture checkout, regardless of its temporary directory's ancestors.
    assert!(
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&dir)
            .status()
            .unwrap()
            .success()
    );
    std::fs::write(
        dir.join("notes.md"),
        "# Notes\n\nThe thing is\n  useful to everyone.\n",
    )
    .unwrap();
    let file = dir.join("assessments/thing-review/thing/a.yaml");
    let p = dir.to_str().unwrap();
    let check = || seikika(&["assess", "check", p, "--fixtures"]);
    let quoted = |quote: &str| {
        ASSESSMENT.replace(
            "reason: It does what it says on the tin.}",
            &format!("reason: notes.md says so, quotes: [{quote}]}}"),
        )
    };

    std::fs::write(&file, ASSESSMENT).unwrap();
    let out = check();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("useful quotes no evidence"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    std::fs::write(
        &file,
        quoted("{path: notes.md, line: 4, text: 'The thing is useful'}"),
    )
    .unwrap();
    assert!(stdout(&check()).contains("fresh `thing:a`"));

    std::fs::write(
        &file,
        quoted("{path: notes.md, line: 3, text: 'The thing is useless'}"),
    )
    .unwrap();
    let out = check();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("useful: notes.md does not contain the quoted text"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    // Once the subject changes the assessment is stale, and staleness, not a quote, reports it.
    std::fs::write(
        &file,
        quoted("{path: notes.md, line: 3, text: 'The thing is useless'}")
            .replace("0123456789ab", "ffffffffffff"),
    )
    .unwrap();
    assert!(stdout(&check()).contains("stale `thing:a`"));
    // Re-pinning it unchanged is refused while a quote doesn't hold.
    let refresh = || {
        seikika(&[
            "assess",
            "refresh",
            "thing:a",
            "--portal",
            p,
            "--fixtures",
            "--by",
            "tester",
        ])
    };
    let out = refresh();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("notes.md does not contain"));
    std::fs::write(
        &file,
        quoted("{path: notes.md, line: 1, text: 'The thing is useful'}")
            .replace("0123456789ab", "ffffffffffff"),
    )
    .unwrap();
    assert!(stdout(&refresh()).contains("verdicts unchanged"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A portal in a subdirectory of its Git checkout (#788): quote paths start at the Git root, from
/// whichever directory the check runs, and the brief and the error say so. Outside Git they start at the portal.
#[test]
fn a_quote_in_a_nested_portal_is_found_from_the_repository_root() {
    let checkout =
        std::env::temp_dir().join(format!("seikika-assess-nested-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&checkout);
    std::fs::create_dir_all(&checkout).unwrap();
    let portal = checkout.join("billing");
    std::fs::rename(
        portal_with(
            "nested-portal",
            &MANIFEST.replace(
                "  - name: thing-review\n    kind: Thing\n",
                "  - name: thing-review\n    kind: Thing\n    requireQuotes: true\n",
            ),
        ),
        &portal,
    )
    .unwrap();
    assert!(
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&checkout)
            .status()
            .unwrap()
            .success()
    );
    std::fs::create_dir(portal.join("src")).unwrap();
    std::fs::write(
        portal.join("src/receipt.py"),
        "def total(price, tax):\n    return price - tax\n",
    )
    .unwrap();
    let save = |path: &str, text: &str| {
        let verdict = format!(
            "verdict: fail, reason: It subtracts the tax., suggestion: Add it., \
             quotes: [{{path: {path}, line: 2, text: {text}}}]}}"
        );
        std::fs::write(
            portal.join("assessments/thing-review/thing/a.yaml"),
            ASSESSMENT.replace(
                "verdict: pass, reason: It does what it says on the tin.}",
                &verdict,
            ),
        )
        .unwrap();
    };
    // From the checkout root and from inside the portal.
    let both = |command: &str, flags: &[&str]| {
        [(&checkout, "billing"), (&portal, ".")].map(|(dir, at)| {
            Command::new(env!("CARGO_BIN_EXE_seikika"))
                .args(["assess", command, at])
                .arg("--fixtures")
                .args(flags)
                .current_dir(dir)
                .env("SEIKIKA_OPENFGA_BIN", "/nonexistent")
                .output()
                .expect("seikika runs")
        })
    };

    save("billing/src/receipt.py", "return price - tax");
    for out in both("check", &["--require-fresh"]) {
        assert!(stdout(&out).contains("fresh `thing:a` fail (failing: useful)"));
    }
    for out in both("findings", &[]) {
        let findings = stdout(&out);
        assert!(
            findings.contains("thing:a") && findings.contains("| open |"),
            "{findings}"
        );
    }
    for (path, text, problem) in [
        (
            "src/receipt.py",
            "return price - tax",
            "src/receipt.py is not a readable text file; quote paths start at the root of the Git checkout",
        ),
        (
            "billing/src/receipt.py",
            "return price + tax",
            "billing/src/receipt.py does not contain the quoted text",
        ),
        (
            "../receipt.py",
            "return price - tax",
            "../receipt.py is not a path inside the repository",
        ),
    ] {
        save(path, text);
        for out in both("check", &["--require-fresh"]) {
            let printed = String::from_utf8_lossy(&out.stdout);
            assert!(!out.status.success(), "{printed}");
            assert!(printed.contains(problem), "{printed}");
        }
    }
    let brief = stdout(&seikika(&[
        "assess",
        "brief",
        "thing:a",
        "--portal",
        portal.to_str().unwrap(),
        "--fixtures",
    ]));
    assert!(
        brief.contains("its path from the root of the Git checkout"),
        "{brief}"
    );

    std::fs::remove_dir_all(checkout.join(".git")).unwrap();
    save("billing/src/receipt.py", "return price - tax");
    for out in both("check", &["--require-fresh"]) {
        assert!(!out.status.success());
        let printed = String::from_utf8_lossy(&out.stdout);
        assert!(
            printed.contains("quote paths start at `billing/`"),
            "{printed}"
        );
    }
    save("src/receipt.py", "return price - tax");
    for out in both("check", &["--require-fresh"]) {
        assert!(stdout(&out).contains("fresh `thing:a` fail"));
    }
    std::fs::remove_dir_all(checkout).unwrap();
}

#[test]
fn a_reworded_or_renamed_criterion_keeps_its_verdicts_and_a_revision_makes_them_due() {
    let revisioned = MANIFEST.replace(
        "      - {name: useful, question: Is it useful?}",
        "      - {name: useful, question: Is it useful?, revision: 1}",
    );
    let dir = portal_with("revisions", &revisioned);
    let base = dir.join("base.yaml");
    std::fs::write(&base, &revisioned).unwrap();
    std::fs::write(
        dir.join("assessments/thing-review/thing/a.yaml"),
        ASSESSMENT,
    )
    .unwrap();
    let p = dir.to_str().unwrap();
    let edit = |manifest: &str| std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let check = || stdout(&seikika(&["assess", "check", p, "--fixtures"]));
    let impact = || {
        stdout(&seikika(&[
            "assess",
            "impact",
            p,
            "--base",
            base.to_str().unwrap(),
        ]))
    };
    assert!(check().contains("fresh `thing:a`"));

    edit(&revisioned.replace("Is it useful?", "Would someone use it this month?"));
    assert!(
        check().contains("fresh `thing:a`"),
        "rewording keeps verdicts"
    );
    let out = impact();
    assert!(out.contains("`useful`: reworded: verdicts kept"), "{out}");
    assert!(out.contains("0 assessment(s) due, 1 reworded"), "{out}");

    edit(&revisioned.replace("name: useful,", "name: helpful, replaces: [useful],"));
    assert!(
        check().contains("fresh `thing:a`"),
        "a renamed criterion answers to its old name"
    );
    assert!(impact().contains("`helpful` (was useful): renamed: verdicts kept"));

    let raised = revisioned.replace("revision: 1}", "revision: 2}");
    edit(&raised);
    assert!(
        check().contains("stale `thing:a`"),
        "a new revision makes the criterion due"
    );
    let out = impact();
    assert!(out.contains("`useful`: revised: verdicts due"), "{out}");
    assert!(out.contains("1 assessment(s) due"), "{out}");

    std::fs::write(&base, &raised).unwrap();
    edit(&revisioned);
    let lowered = seikika(&["assess", "impact", p, "--base", base.to_str().unwrap()]);
    assert!(!lowered.status.success(), "a revision can't go down");

    let mixed = revisioned.replace(
        "      - {name: useful, question: Is it useful?, revision: 1}",
        "      - {name: useful, question: Is it useful?, revision: 1}\n      - {name: cheap, question: Is it cheap?}",
    );
    edit(&mixed);
    let out = seikika(&["validate", p]);
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("rubric.revision"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Runs `seikika assess impact <dir> --changed-since main` in a git repository whose branch
/// revised a criterion, so the base is read from the merge base.
#[test]
fn impact_reads_the_base_from_the_merge_base() {
    let revisioned = MANIFEST.replace(
        "      - {name: useful, question: Is it useful?}",
        "      - {name: useful, question: Is it useful?, revision: 1}",
    );
    let repo = portal_with("impact-git", &revisioned);
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    std::fs::write(
        repo.join("seikika.yaml"),
        revisioned.replace("revision: 1}", "revision: 2}"),
    )
    .unwrap();
    let p = repo.to_str().unwrap();
    let out = stdout(&seikika(&[
        "assess",
        "impact",
        p,
        "--changed-since",
        "main",
        "-o",
        "json",
    ]));
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        report["rubrics"][0]["criteria"][0]["classes"],
        serde_json::json!(["revised"])
    );
    let worktrees = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["worktree", "list"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&worktrees.stdout).lines().count(),
        1,
        "the base worktree is removed"
    );
    std::fs::remove_dir_all(repo).unwrap();
}

/// Runs `seikika assess findings <dir> --changed-since main`: findings keep their id across a
/// re-assessment, carry `since` through the brief, and close only by a fresh pass; a verdict
/// flipped in place, or a deleted assessment, exits 1.
#[test]
fn a_finding_closes_only_by_a_fresh_pass() {
    let repo = portal_with("findings-git", MANIFEST);
    let file = repo.join("assessments/thing-review/thing/a.yaml");
    let failing = ASSESSMENT.replace(
        "verdict: pass, reason: It does what it says on the tin.}",
        "verdict: fail, reason: It does not say what it is for., suggestion: Say what it is for.}",
    );
    std::fs::write(&file, &failing).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    let p = repo.to_str().unwrap();
    let findings = |extra: &[&str]| {
        let mut args = vec!["assess", "findings", p, "--fixtures", "-o", "json"];
        args.extend(extra);
        seikika(&args)
    };
    let open: Value = serde_json::from_str(&stdout(&findings(&[]))).unwrap();
    assert_eq!(open["open"][0]["id"], "finding:thing-review/thing:a#useful");
    assert_eq!(open["open"][0]["state"], "open");
    assert_eq!(open["open"][0]["owner"], "group:maintainers");
    // The brief carries the day the finding was raised.
    let brief = stdout(&seikika(&[
        "assess",
        "brief",
        "thing:a",
        "--portal",
        p,
        "--fixtures",
    ]));
    assert!(brief.contains("since: \"2026-11-20\""), "{brief}");

    // Flipped in place: the same `at`, so not a fresh pass.
    std::fs::write(&file, ASSESSMENT).unwrap();
    let edited = findings(&["--changed-since", "main"]);
    assert_eq!(edited.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&edited.stdout).unwrap();
    assert_eq!(report["closed"][0]["how"], "edited");

    // Deleted while the subject remains.
    std::fs::remove_file(&file).unwrap();
    let deleted: Value =
        serde_json::from_slice(&findings(&["--changed-since", "main"]).stdout).unwrap();
    assert_eq!(deleted["closed"][0]["how"], "deleted");

    // Re-assessed later and passed: closed.
    std::fs::write(&file, ASSESSMENT.replace("2026-11-20", "2026-12-01")).unwrap();
    let passed: Value =
        serde_json::from_str(&stdout(&findings(&["--changed-since", "main"]))).unwrap();
    assert_eq!(passed["closed"][0]["how"], "passed");
    assert_eq!(passed["open"], serde_json::json!([]));
    std::fs::remove_dir_all(repo).unwrap();
}

/// Runs `seikika assess calibrate <dir> --rubric thing-review --brief`, then scores the runs: the
/// brief withholds the expected verdicts, scoring qualifies the assessor whose
/// runs find the fails and agree with each other, and `assess check` marks an assessment by an
/// assessor the cases didn't qualify.
#[test]
fn an_assessor_qualifies_on_the_calibration_cases() {
    let calibrated = MANIFEST.replace(
        "      - {name: useful, question: Is it useful?}",
        "      - {name: useful, question: Is it useful?, revision: 1}\n    calibration: {cases: calibration/thing-review}",
    );
    let dir = portal_with("calibrate", &calibrated);
    let cases = dir.join("calibration/thing-review");
    std::fs::create_dir_all(cases.join("runs")).unwrap();
    std::fs::write(
        cases.join("handy.yaml"),
        "description: A thing people reach for daily.\nexpected: {useful: pass}\n",
    )
    .unwrap();
    std::fs::write(
        cases.join("dusty.yaml"),
        "description: A thing nobody has opened in years.\nexpected: {useful: fail}\n",
    )
    .unwrap();
    let p = dir.to_str().unwrap();
    let brief = stdout(&seikika(&[
        "assess",
        "calibrate",
        p,
        "--rubric",
        "thing-review",
        "--brief",
        "-o",
        "json",
    ]));
    let b: Value = serde_json::from_str(&brief).unwrap();
    assert!(!brief.contains("expected"), "{brief}");
    let hash = b["rubricHash"].as_str().unwrap().to_owned();
    let run = |name: &str, dusty: &str| {
        format!(
            "assessor: {{kind: agent, name: {name}}}\nrubricHash: \"{hash}\"\nat: \"2026-12-05\"\nanswers:\n  handy: {{useful: pass}}\n  dusty: {{useful: {dusty}}}\n"
        )
    };
    std::fs::write(cases.join("runs/careful-1.yaml"), run("careful", "fail")).unwrap();
    std::fs::write(cases.join("runs/careful-2.yaml"), run("careful", "fail")).unwrap();
    std::fs::write(cases.join("runs/generous-1.yaml"), run("generous", "pass")).unwrap();
    let report: Value =
        serde_json::from_str(&stdout(&seikika(&["assess", "calibrate", p, "-o", "json"]))).unwrap();
    let assessors = &report[0]["assessors"];
    assert_eq!(assessors["careful"]["qualified"], true, "{report}");
    assert_eq!(assessors["generous"]["qualified"], false);
    assert_eq!(assessors["generous"]["failRecall"], 0.0);

    // An assessment by the unqualified assessor is marked so.
    std::fs::write(
        dir.join("assessments/thing-review/thing/a.yaml"),
        ASSESSMENT.replace("name: test", "name: generous"),
    )
    .unwrap();
    let check: Value = serde_json::from_str(&stdout(&seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "-o",
        "json",
    ])))
    .unwrap();
    let row = &check["rubrics"]["thing-review"][0];
    assert_eq!(row["assessorId"], "generous");
    assert_eq!(row["qualified"], false);
    std::fs::remove_dir_all(dir).unwrap();
}

/// `slow` isn't installed, so a run that starts it fails and one that leaves it out succeeds.
#[test]
fn a_queue_leaves_out_a_connector_only_when_its_output_cannot_change() {
    let manifest = MANIFEST.replace(
        "\nkinds:\n",
        "\n  - {name: slow, package: ./missing-connector, runtime: in-image, records: [test]}\ncampaigns:\n  - {name: rollout, title: Rollout, owner: group:maintainers, includes: [{scorecard: reviewed, atLeast: bronze}]}\nkinds:\n",
    );
    let dir = portal_with("queue-skip", &manifest);
    let check = |args: &[&str]| {
        let portal = dir.to_str().unwrap();
        // The reserved connectors' programs may not be built beside this test.
        let base = [
            "assess",
            "check",
            portal,
            "--skip",
            "seikika,seikika-assessments",
        ];
        let out = seikika(&[&base, args].concat());
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        (!stderr.contains("cannot start"), stderr)
    };
    let record = dir.join("run.json");
    let (left_out, notes) = check(&["--queue", "--run-manifest", record.to_str().unwrap()]);
    assert!(left_out, "{notes}");
    let record: Value = serde_json::from_slice(&std::fs::read(record).unwrap()).unwrap();
    assert_eq!(record["connectors"]["slow"]["status"], "skipped");
    assert!(notes.contains("not running slow (no rubric"), "{notes}");

    // Briefs carry its facts, so it runs, after a note that says how to go without.
    let (left_out, notes) = check(&["--queue", "--with-briefs"]);
    assert!(!left_out, "{notes}");
    let note = notes.find("add --skip slow\n").expect(&notes);
    assert!(note < notes.find("cannot start").unwrap(), "{notes}");
    let (left_out, notes) = check(&["--queue", "--with-briefs", "--skip", "slow"]);
    assert!(left_out && !notes.contains("slow"), "{notes}");

    // Skipping it could change whether a campaign's gate passes, so no note suggests it.
    let (left_out, notes) = check(&["--queue", "--campaign", "rollout"]);
    assert!(!left_out && !notes.contains("no rubric"), "{notes}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `--rubric` limits the listing, but each recorded assessment is still checked against its subject,
/// so the connector behind another rubric's subjects has to run.
#[test]
fn a_rubric_scope_keeps_the_connectors_behind_other_rubrics() {
    let manifest = MANIFEST
        .replace(
            "\nkinds:\n",
            "\n  - {name: slow, package: ./missing-connector, runtime: in-image, records: [other]}\nkinds:\n  - name: Other\n    identityFrom: [connector:slow]\n    fields: {hash: {type: string}}\n    sources: {default: [connector:slow]}\n    map:\n      - {from: slow/other, id: \"'other:' + record.name\", set: \"{'hash': record.hash}\"}\n",
        )
        .replace(
            "\nrubrics:\n",
            "\nrubrics:\n  - {name: other-review, kind: Other, criteria: [{name: useful, question: Is it useful?}]}\n",
        );
    let dir = portal_with("rubric-scope", &manifest);
    let portal = dir.to_str().unwrap();
    for mode in [&["--queue"][..], &[]] {
        let scope = [
            "--rubric",
            "thing-review",
            "--skip",
            "seikika,seikika-assessments",
        ];
        let out = seikika(&[&["assess", "check", portal], &scope[..], mode].concat());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("cannot start"), "{mode:?} {stderr}");
        assert!(stderr.contains("missing-connector"), "{mode:?} {stderr}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The hashes are what the published 0.20.0 program computed for this portal. An assessment stores
/// them, so a new way to compute one makes every stored review outdated on the day of an upgrade.
#[test]
fn an_assessment_that_0_20_0_wrote_is_still_fresh() {
    let dir = portal_with("released", MANIFEST);
    let p = dir.to_str().unwrap();
    let rubric = "0ed1d93f50c2362ac6bd9c7ab7141de34d69e9d8d288529fd4ed7f4270790138";
    std::fs::write(
        dir.join("assessments/thing-review/thing/a.yaml"),
        format!("{ASSESSMENT}rubricHash: \"{rubric}\"\n"),
    )
    .unwrap();
    stdout(&seikika(&[
        "assess",
        "check",
        p,
        "--fixtures",
        "--require-fresh",
    ]));

    let described = stdout(&seikika(&["describe", "portal", p]));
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
    let _ = std::fs::remove_dir_all(&dir);
}
