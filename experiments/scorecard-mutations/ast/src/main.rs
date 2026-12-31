//! Run the archived Gold portal and verify the observed assertion failures.
mod panel;
mod plan;
use plan::Case;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::Instant,
};
use tempfile::{TempDir, tempdir};

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn yaml(path: &Path) -> Value {
    serde_norway::from_slice(&fs::read(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn cli(root: &Path, args: &[&str]) -> Output {
    let o = Command::new("timeout")
        .args([
            if args.contains(&"--mutations") {
                "240"
            } else {
                "90"
            },
            "seikika",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        matches!(o.status.code(), Some(0 | 1)),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    o
}

const BEFORE: &str = "e13104f46f2c00ed4e223058ad7bb45b24be0573";
const FALSE: &str = "evaluated to Bool(false)";

fn archive(rev: &str) -> TempDir {
    let dir = tempdir().unwrap();
    let dest = tempfile::NamedTempFile::new().unwrap();
    assert!(
        Command::new("git")
            .args([
                "archive",
                rev,
                ".seikika",
                "packages",
                "examples",
                "docs/decisions",
                "crates/seikika-connector-tokei/Cargo.toml"
            ])
            .stdout(dest.reopen().unwrap())
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("tar")
            .arg("-xf")
            .arg(dest.path())
            .current_dir(dir.path())
            .status()
            .unwrap()
            .success()
    );
    dir
}

fn test(root: &Path, portal: &str) -> Vec<Value> {
    let out = cli(root, &["test", portal, "--format", "json"]);
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    let rows = report["results"].as_array().unwrap();
    assert!(!rows.is_empty());
    let n = rows
        .iter()
        .filter(|row| !row["passed"].as_bool().unwrap())
        .count();
    assert_eq!(report["failed"], n);
    assert_eq!(out.status.success(), n == 0);
    rows.clone()
}
fn roster(rows: &[Value]) -> Vec<Value> {
    rows.iter().map(|r| json!([r["file"], r["name"]])).collect()
}

struct Suite {
    portal: String,
    roster: Vec<Value>,
    refs: Vec<BTreeSet<String>>,
}

impl Suite {
    fn baseline(root: &Path, portal: &str) -> Self {
        let rows = test(root, portal);
        assert!(rows.iter().all(|r| r["passed"] == true));
        Self::from_roster(root, portal, roster(&rows))
    }

    fn from_roster(root: &Path, portal: &str, roster: Vec<Value>) -> Self {
        let mut cases = BTreeMap::new();
        let refs = roster
            .iter()
            .map(|pair| {
                let file = pair[0].as_str().unwrap();
                let doc = cases
                    .entry(file)
                    .or_insert_with(|| yaml(&root.join(portal).join(file)));
                let case = doc["assert"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["name"] == pair[1])
                    .unwrap();
                seikika_expr::analysis::referenced_scorecards(case["expect"].as_str().unwrap())
                    .unwrap()
            })
            .collect();
        Self {
            portal: portal.into(),
            roster,
            refs,
        }
    }
    fn grade(&self, cards: &[String], rows: &[Value]) -> Value {
        assert_eq!(roster(rows), self.roster, "assertion roster changed");
        let failures: BTreeMap<_, _> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r["passed"] == false)
            .map(|(i, r)| (i, r["error"].as_str().unwrap()))
            .collect();
        self.classify(cards, &failures)
    }

    fn classify(&self, cards: &[String], failures: &BTreeMap<usize, &str>) -> Value {
        assert!(!cards.is_empty() && failures.keys().all(|i| *i < self.roster.len()));
        let caught = cards.iter().all(|card| {
            failures
                .iter()
                .any(|(&i, &err)| err == FALSE && self.refs[i].contains(card))
        });
        let status = if failures.is_empty() {
            "survived"
        } else if caught {
            "killed"
        } else if failures.values().any(|&err| err != FALSE) {
            "invalid"
        } else {
            "unrelated"
        };
        json!({"status":status,"failures":failures})
    }
}

fn reference(path: &Path) -> BTreeMap<String, Value> {
    let old = read(path);
    assert_eq!(old["revision"], BEFORE);
    let mut map = BTreeMap::new();
    for row in old["results"].as_array().unwrap() {
        let cards = row["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("+");
        let k = format!(
            "{cards}/{}/{}@root",
            row["rule"].as_str().unwrap(),
            row["edit"].as_str().unwrap()
        );
        assert!(map.insert(k, row.clone()).is_none());
    }
    map
}

fn verify(old: &Value, actual: &Value, package: bool) {
    if package {
        assert_eq!(actual["failures"], old["failures"]);
    } else {
        assert_eq!(actual["status"], old["status"]);
        let mut errors = old["errors"].clone();
        for idx in old["failures"].as_array().unwrap() {
            let i = idx.to_string();
            if errors[&i].is_null() {
                errors[&i] = json!(FALSE);
            }
        }
        assert_eq!(actual["failures"], errors);
    }
}

fn run_case(root: &Path, case: &Case, suite: &Suite) -> Value {
    let dir = tempdir().unwrap();
    assert!(
        Command::new("cp")
            .args(["-R"])
            .arg(root.join("."))
            .arg(dir.path())
            .status()
            .unwrap()
            .success()
    );
    fs::write(dir.path().join(&case.file), &case.patch).unwrap();
    let rows = test(dir.path(), &suite.portal);
    suite.grade(&case.cards, &rows)
}

// The extra package panel shares the historical package rosters.
fn prior_file(arm: &str, dir: &Path) -> PathBuf {
    let panel = if arm == "supplement" { "packages" } else { arm };
    dir.join(format!("{panel}.json"))
}

fn selected(arm: &str, case: &Case, prior: &BTreeMap<String, Value>) -> bool {
    match arm {
        "after" => true,
        "supplement" => case.package().is_some() && !prior.contains_key(&case.key()),
        _ => prior.contains_key(&case.key()),
    }
}

fn replay(arm: &str, root: &Path, cases: &[Case], dir: &Path) {
    let started = Instant::now();
    let packages = matches!(arm, "packages" | "supplement");
    let prior = prior_file(arm, dir);
    let old = reference(&prior);
    let reference = read(&prior);
    let mut suites = BTreeMap::new();
    let mut jobs = vec![];
    for c in cases.iter().filter(|c| selected(arm, c, &old)) {
        let portal = if packages {
            let p = c.package().unwrap();
            format!("packages/{p}/tests")
        } else {
            ".seikika".to_owned()
        };
        let suite = suites
            .entry(portal.clone())
            .or_insert_with(|| Suite::baseline(root, &portal));
        let roster = if packages {
            &reference["assertions"][c.package().unwrap()]
        } else {
            &reference["assertions"]
        };
        assert_eq!(&suite.roster, roster.as_array().unwrap());
        jobs.push((c, portal));
    }
    eprintln!("{arm}: {} edits", jobs.len());
    let results: BTreeMap<_, _> = jobs
        .par_iter()
        .map(|(case, portal)| {
            let key = case.key();
            let actual = run_case(root, case, &suites[portal]);
            if let Some(expected) = old.get(&key) {
                verify(expected, &actual, packages);
            }
            eprintln!("{arm} {key} {}", actual["status"]);
            (key, actual)
        })
        .collect();
    assert_eq!(jobs.len(), results.len());
    for s in suites.values() {
        assert_eq!(Suite::baseline(root, &s.portal).roster, s.roster);
    }
    save(
        &dir.join("ast").join(format!("{arm}.json")),
        &json!(results),
    );
    eprintln!("{arm} {}s", started.elapsed().as_secs());
}

fn save(path: &Path, doc: &Value) {
    fs::write(path, serde_json::to_string_pretty(doc).unwrap() + "\n").unwrap()
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "panel") {
        panel::compare(&args[1..]);
        return;
    }
    let dir = PathBuf::from("experiments/scorecard-mutations");
    let old = reference(&dir.join("before.json"));
    let before = archive(BEFORE);
    let after = archive(BEFORE);
    add_suite(after.path(), "outcomes", false);
    add_suite(after.path(), "mixed", true);
    let cases = plan::plan(before.path());
    let other = plan::plan(after.path());
    assert_eq!(cases.len(), other.len());
    let mut manifest = BTreeMap::new();
    for (case, repeat) in cases.iter().zip(&other) {
        assert_eq!(case.key(), repeat.key());
        assert_eq!(case.patch, repeat.patch);
        let family = if let Some(r) = old.get(&case.key()) {
            assert_eq!(case.original, r["original"]);
            assert_eq!(case.replacement, r["mutant"]);
            "historical"
        } else if case.probe {
            "nested"
        } else {
            "additional"
        };
        let entry = json!({
            "family":family, "file":case.file,
            "original":case.original, "mutant":case.replacement
        });
        assert!(manifest.insert(case.key(), entry).is_none());
    }
    assert_eq!(old.len(), 166);
    assert!(old.keys().all(|k| manifest.contains_key(k)));
    for arm in ["before", "after", "packages"] {
        let prior = reference(&dir.join(format!("{arm}.json")));
        let keys = cases
            .iter()
            .filter(|c| old.contains_key(&c.key()) && (arm != "packages" || c.package().is_some()))
            .map(Case::key)
            .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), if arm == "packages" { 55 } else { 166 });
        assert_eq!(keys, prior.keys().cloned().collect());
        for (id, row) in prior {
            assert_eq!(row["original"], manifest[&id]["original"]);
            assert_eq!(row["mutant"], manifest[&id]["mutant"]);
        }
    }
    let plan_file = dir.join("ast/plan.json");
    if args == ["adjudicate"] {
        assert_eq!(read(&plan_file), json!(manifest));
        add_suite(after.path(), "mutations", true);
        adjudicate(after.path(), &cases, &dir.join("ast"));
        return;
    }
    if args == ["check"] {
        assert_eq!(read(&plan_file), json!(manifest), "plan changed");
        for arm in ["before", "after", "packages", "supplement"] {
            audit(
                arm,
                if arm == "after" {
                    after.path()
                } else {
                    before.path()
                },
                &cases,
                &dir,
            );
        }
        combined(&dir, &old);
        return;
    }
    if args == ["witness"] {
        witness(after.path(), &cases, &dir);
        return;
    }
    assert!(
        args.iter().all(|a| matches!(
            a.as_str(),
            "after" | "before" | "packages" | "supplement" | "plan"
        )),
        "unknown arm"
    );
    save(&plan_file, &json!(manifest));
    rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build_global()
        .unwrap();
    for arm in ["after", "before", "packages", "supplement"] {
        if std::env::args().len() == 1 || std::env::args().skip(1).any(|a| a == arm) {
            replay(
                arm,
                if arm == "after" {
                    after.path()
                } else {
                    before.path()
                },
                &cases,
                &dir,
            );
        }
    }
}

// Regrade persisted observations from the actual CEL assertions, without
// trusting the earlier classification or rerunning hundreds of CLI calls.
fn audit(arm: &str, root: &Path, cases: &[Case], dir: &Path) {
    let prior = prior_file(arm, dir);
    let old = reference(&prior);
    let reference = read(&prior);
    let actual = read(&dir.join("ast").join(format!("{arm}.json")));
    let rows = actual.as_object().unwrap();
    let mut suites = BTreeMap::new();
    let mut counts = BTreeMap::new();
    let mut seen = 0;
    for case in cases {
        let id = case.key();
        if !selected(arm, case, &old) {
            continue;
        }
        let (portal, assertions) = if matches!(arm, "packages" | "supplement") {
            let name = case.package().unwrap();
            (
                format!("packages/{name}/tests"),
                &reference["assertions"][name],
            )
        } else {
            (".seikika".into(), &reference["assertions"])
        };
        let suite = suites.entry(portal.clone()).or_insert_with(|| {
            Suite::from_roster(root, &portal, assertions.as_array().unwrap().clone())
        });
        let result = &rows[&id];
        let failures = result["failures"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(i, e)| (i.parse().unwrap(), e.as_str().unwrap()))
            .collect();
        assert_eq!(suite.classify(&case.cards, &failures), *result, "{id}");
        let group = if let Some(r) = old.get(&id) {
            verify(r, result, arm == "packages");
            "historical"
        } else if case.probe {
            "nested"
        } else {
            "additional"
        };
        *counts
            .entry((group, result["status"].as_str().unwrap()))
            .or_insert(0) += 1;
        seen += 1;
    }
    assert_eq!(seen, rows.len());
    println!("{arm} {counts:?}");
}

// These two collector invariants were established in the original study.
// No exclusion applies to the additional, unadjudicated probes.
fn combined(dir: &Path, historical: &BTreeMap<String, Value>) {
    let packages = read(&dir.join("ast/packages.json"));
    for arm in ["before", "after"] {
        let root = read(&dir.join("ast").join(format!("{arm}.json")));
        let mut counts = BTreeMap::new();
        for id in historical.keys() {
            if matches!(
                id.as_str(),
                "maintainer-plugin/mcp-declared/drop-left@root"
                    | "meta-connector/has-fixtures/drop-left@root"
            ) {
                assert_eq!(root[id]["status"], "survived");
                assert_ne!(packages[id]["status"], "killed");
                continue;
            }
            let family = match id.rsplit_once('/').unwrap().1 {
                "edge@root" => "boundary",
                "invert@root" => "inversion",
                "drop-left@root" | "drop-right@root" => "deletion",
                _ => panic!("unexpected historical edit {id}"),
            };
            let pair = counts.entry(family).or_insert((0, 0));
            pair.1 += 1;
            if root[id]["status"] == "killed" || packages[id]["status"] == "killed" {
                pair.0 += 1;
            }
        }
        println!("combined {arm} (caught, eligible) {counts:?}");
    }
}
// Post-hoc diagnosis only. Never include these records in the measured arms.
fn witness(root: &Path, cases: &[Case], dir: &Path) {
    use std::io::Write;
    let fixtures = root.join(".seikika/fixtures/surfaces.ndjson");
    let page = fs::read_to_string(&fixtures)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["externalId"] == "page:ready")
        .unwrap();
    let mut data = fs::OpenOptions::new().append(true).open(fixtures).unwrap();
    let mut tests = fs::OpenOptions::new()
        .append(true)
        .open(root.join(".seikika/tests/standards.test.yaml"))
        .unwrap();
    for (name, alternative, exists, reason) in [
        ("no-route", "absent", false, "Needs search"),
        ("no-reason", "ready", true, ""),
    ] {
        let mut record = page.clone();
        record["externalId"] = json!(format!("page:{name}"));
        let row = &mut record["data"];
        row["id"] = json!(name);
        row["alternative"] = json!(alternative);
        row["alternativeExists"] = json!(exists);
        row["reason"] = json!(reason);
        writeln!(data, "{record}").unwrap();
        writeln!(tests,"  - name: {name}\n    expect: score('maintainer-page-intent', 'page:{name}').rules['alternative-explained'] == 'fail'").unwrap();
    }
    let runner_path = root.join(".seikika/fixtures/maintainer-task-runner.ndjson");
    let mut runner = fs::read_to_string(&runner_path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["externalId"] == "task-runner:just:justfile")
        .unwrap();
    runner["data"]["path"] = json!("demo/justfile");
    runner["data"]["ciPinned"] = json!(true);
    runner["externalId"] = json!("task-runner:just:demo/justfile");
    let mut runners = fs::OpenOptions::new()
        .append(true)
        .open(runner_path)
        .unwrap();
    writeln!(runners, "{runner}").unwrap();
    for (name, id) in [
        ("no-minimum", "just:demo/justfile"),
        ("no-ci-pin", "task:Taskfile.yml"),
    ] {
        writeln!(tests,"  - name: {name}\n    expect: score('maintainer-task-runner', 'task-runner:{id}').rules['runner-pinned'] == 'fail'").unwrap();
    }
    let skill_path = root.join(".seikika/fixtures/maintainer.ndjson");
    let mut skill = fs::read_to_string(&skill_path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["externalId"] == "skill:plugins/demo/focused")
        .unwrap();
    let description = "Use when testing CLI";
    skill["data"]["description"] = json!(description);
    skill["data"]["descriptionChars"] = json!(description.chars().count());
    skill["data"]["triggerCues"] = json!(["when"]);
    skill["data"]["name"] = json!("twenty");
    skill["data"]["dir"] = json!("plugins/demo/twenty");
    skill["data"]["path"] = json!("plugins/demo/twenty/SKILL.md");
    skill["externalId"] = json!("skill:plugins/demo/twenty");
    let mut skills = fs::OpenOptions::new()
        .append(true)
        .open(skill_path)
        .unwrap();
    writeln!(skills, "{skill}").unwrap();
    writeln!(tests,"  - name: twenty-chars\n    expect: score('maintainer-skill', 'skill:plugins/demo/twenty').rules['description-says-when'] == 'pass'").unwrap();
    let suite = Suite::baseline(root, ".seikika");
    let mut results = BTreeMap::new();
    for c in cases.iter().filter(|c| {
        c.key()
            .starts_with("maintainer-page-intent/alternative-explained/drop-")
            || c.key()
                .starts_with("maintainer-task-runner/runner-pinned/drop-")
            || c.key() == "maintainer-skill/description-says-when/edge@root.0.0"
    }) {
        let result = run_case(root, c, &suite);
        assert_eq!(result["status"], "killed");
        let hit = match (c.rule.as_str(), c.id.as_str()) {
            ("alternative-explained", "drop-left@root") => "no-route",
            ("alternative-explained", "drop-right@root") => "no-reason",
            ("runner-pinned", "drop-left@root") => "no-minimum",
            ("runner-pinned", "drop-right@root") => "no-ci-pin",
            ("description-says-when", "edge@root.0.0") => "twenty-chars",
            _ => unreachable!(),
        };
        let i = suite.roster.iter().position(|x| x[1] == hit).unwrap();
        assert_eq!(result["failures"][i.to_string()], FALSE);
        results.insert(c.key(), hit);
    }
    assert_eq!(results.len(), 5);
    save(&dir.join("ast/witness.json"), &json!(results));
}

// Reconstruct the second arm after a squash merge without a transient branch SHA.
fn add_suite(root: &Path, name: &str, isolated: bool) {
    use std::io::Write;
    let suite = format!("tests/{name}.test.yaml");
    let portal = root.join(".seikika");
    fs::copy(Path::new(".seikika").join(&suite), portal.join(&suite)).unwrap();
    if isolated {
        let set = format!("fixture-sets/{name}");
        fs::create_dir_all(portal.join("fixture-sets")).unwrap();
        assert!(
            Command::new("cp")
                .arg("-R")
                .arg(Path::new(".seikika").join(&set))
                .arg(portal.join(&set))
                .status()
                .unwrap()
                .success()
        );
    }
    let mut manifest = fs::OpenOptions::new()
        .append(true)
        .open(portal.join("seikika.yaml"))
        .unwrap();
    writeln!(manifest, "  - {suite}").unwrap();
}

fn adjudicate(root: &Path, cases: &[Case], dir: &Path) {
    let plan = read(&dir.join("plan.json"));
    let after = read(&dir.join("after.json"));
    let supplement = read(&dir.join("supplement.json"));
    let pending: Vec<_> = cases
        .iter()
        .filter(|c| {
            let id = c.key();
            plan[&id]["family"] != "historical"
                && after[&id]["status"] != "killed"
                && supplement[&id]["status"] != "killed"
        })
        .collect();
    assert_eq!(pending.len(), 27);
    let suite = Suite::baseline(root, ".seikika");
    let out = cli(
        root,
        &["test", ".seikika", "--mutations", "--format", "json"],
    );
    assert!(out.status.success());
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(roster(report["results"].as_array().unwrap()), suite.roster);
    let edits = report["mutations"].as_array().unwrap();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(3)
        .build()
        .unwrap();
    let results: BTreeMap<_, _> = pool.install(|| {
        pending
            .par_iter()
            .map(|case| {
                let id = case.key();
                let matches: Vec<_> = edits
                    .iter()
                    .filter(|e| {
                        e["scorecard"] == case.cards[0]
                            && e["rule"] == case.rule
                            && e["id"] == case.id
                    })
                    .collect();
                assert_eq!(matches.len(), 1, "{id}");
                let edit = matches[0];
                assert_eq!(edit["original"], case.original, "{id}");
                let edit = &edit["portal"];
                let mut observed = run_case(root, case, &suite);
                assert_eq!(edit["status"], observed["status"], "{id}");
                if edit["status"] == "killed" {
                    assert!(
                        suite.roster.iter().enumerate().any(|(i, pair)| {
                            observed["failures"][i.to_string()] == FALSE
                                && edit["witness"]
                                    == format!(
                                        "{} / {}",
                                        pair[0].as_str().unwrap(),
                                        pair[1].as_str().unwrap()
                                    )
                        }),
                        "unconfirmed witness for {id}"
                    );
                }
                observed["witness"] = edit["witness"].clone();
                (id, observed)
            })
            .collect()
    });
    assert_eq!(results.len(), pending.len());
    save(&dir.join("adjudication.json"), &json!(results));
}
#[cfg(test)]
mod tests {
    use super::*;

    fn suite() -> Suite {
        Suite {
            portal: "test".into(),
            roster: vec![json!(["suite", "first"]), json!(["suite", "second"])],
            refs: vec![
                BTreeSet::from(["one".into()]),
                BTreeSet::from(["two".into()]),
            ],
        }
    }

    #[test]
    fn errors_are_never_positive_evidence() {
        let misses = BTreeMap::from([(0, "No such key: evidence"), (1, FALSE)]);
        let suite = suite();
        assert_eq!(
            suite.classify(&["one".into()], &misses)["status"],
            "invalid"
        );
        assert_eq!(suite.classify(&["two".into()], &misses)["status"], "killed");
        assert_eq!(
            suite.classify(&["one".into()], &BTreeMap::new())["status"],
            "survived"
        );
    }

    #[test]
    fn each_consumer_of_a_shared_edit_needs_a_hit() {
        let suite = suite();
        let mut hits = BTreeMap::from([(0, FALSE)]);
        let both = ["one".into(), "two".into()];
        assert_eq!(suite.classify(&both, &hits)["status"], "unrelated");
        hits.insert(1, FALSE);
        assert_eq!(suite.classify(&both, &hits)["status"], "killed");
    }

    #[test]
    #[should_panic(expected = "assertion roster changed")]
    fn missing_rows_are_not_survival() {
        suite().grade(&["one".into()], &[]);
    }
}
