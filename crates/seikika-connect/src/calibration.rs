//! Calibration: whether an assessor's verdicts on a rubric can be trusted
//! (D01M92BWVM0DGQ2WAM3F7CZGK53, docs/design/assessment-trust.md §6).
//!
//! A rubric's `calibration.cases` directory holds **cases**, one YAML file each: what the brief
//! shows (`description`, `facts`) and the verdict each criterion should get (`expected`). An
//! assessor answers them from the calibration brief and commits each **run** under `runs/`: its
//! identity, the rubric version it answered and a verdict per case and criterion. Seikika calls no
//! model (D79); it scores the runs.
//!
//! | Measure | Of | Bar (default) |
//! |---|---|---|
//! | Agreement | Gwet's AC1 between the assessor's verdicts and the expected ones, over pass, fail and unsure | `minAgreement` (0.6) |
//! | Fail recall | Expected fails the assessor also failed | `minFailRecall` (0.7) |
//! | Stability | Pairs of the assessor's runs that agree on a case and criterion, when it has two or more | `minStability` (0.85) |
//!
//! An assessor is **qualified** on the rubric when its current runs (on the rubric's version) meet
//! every bar. Runs on an earlier version are reported, not counted.

use crate::assessment::{identity, rubric_hash};
use seikika_model::manifest::{Calibration, Rubric};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One run's verdicts, keyed by `(case, criterion identity)`.
type Answers = BTreeMap<(String, String), String>;

/// The verdicts agreement is measured over.
const VERDICTS: [&str; 3] = ["pass", "fail", "unsure"];

/// Who an assessor is, for calibration: `name`, then `/model`, `@version` and `#config` when given.
/// Two assessments with the same id were made by the same harness, model and configuration.
pub fn assessor_id(assessor: &Value) -> String {
    let part = |k: &str| {
        assessor[k]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let mut id = part("name").unwrap_or_default().to_owned();
    for (key, sep) in [("model", "/"), ("version", "@"), ("config", "#")] {
        if let Some(v) = part(key) {
            id.push_str(sep);
            id.push_str(v);
        }
    }
    id
}

/// One calibration case: its name, what the assessor sees, and the expected verdict per criterion
/// identity.
#[derive(Debug, Clone)]
pub struct Case {
    /// The case's `case` key, or its file name without the extension.
    pub name: String,
    /// What the brief shows the assessor about the subject.
    pub description: Value,
    /// Facts the brief shows beside the description, as an entity's fields would be.
    pub facts: Value,
    /// The verdict each criterion should get, keyed by criterion identity.
    pub expected: BTreeMap<String, String>,
}

/// A rubric's calibration set, read from disk: its cases, its runs `(file, document)`, and what is
/// wrong with either.
#[derive(Debug, Default)]
pub struct Set {
    /// The cases, in file-name order.
    pub cases: Vec<Case>,
    /// Each run under `runs/`: its file name and the parsed document.
    pub runs: Vec<(String, Value)>,
    /// What makes the set unusable, one sentence each; empty when it can be scored.
    pub problems: Vec<String>,
}

/// A YAML parser, supplied by the caller so this crate needs none.
pub type Parse<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

fn yaml_files(dir: &Path, parse: Parse) -> Vec<(String, Result<Value, String>)> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "yaml" || x == "yml"))
        .map(|p| {
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let doc = std::fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|t| parse(&t));
            (name, doc)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The criterion identity a name answers under `r`: its own or a name it replaces.
fn criterion(r: &Rubric, name: &str) -> Option<String> {
    r.criteria
        .iter()
        .find(|c| c.name == name || c.replaces.iter().any(|old| old == name))
        .map(|c| identity(c).to_owned())
}

/// A verdict as a run or case writes it: `fail`, or `{verdict: fail, reason: …}`.
fn verdict(v: &Value) -> Option<&str> {
    v.as_str()
        .or_else(|| v["verdict"].as_str())
        .filter(|v| VERDICTS.contains(v))
}

/// Read the cases and runs of `c` from `portal_dir`, against rubric `r`.
pub fn read(portal_dir: &Path, r: &Rubric, c: &Calibration, parse: Parse) -> Set {
    let dir = portal_dir.join(&c.cases);
    let mut set = Set::default();
    for (file, doc) in yaml_files(&dir, parse) {
        let doc = match doc {
            Ok(d) => d,
            Err(e) => {
                set.problems.push(format!("{file}: {e}"));
                continue;
            }
        };
        let name = doc["case"].as_str().map_or_else(
            || {
                file.trim_end_matches(".yaml")
                    .trim_end_matches(".yml")
                    .to_owned()
            },
            str::to_owned,
        );
        let mut expected = BTreeMap::new();
        for (k, v) in doc["expected"].as_object().into_iter().flatten() {
            match (criterion(r, k), verdict(v)) {
                (Some(id), Some(v)) => {
                    expected.insert(id, v.to_owned());
                }
                (None, _) => set
                    .problems
                    .push(format!("{file}: {k} is not a criterion of {}", r.name)),
                (_, None) => set
                    .problems
                    .push(format!("{file}: {k} expects pass, fail or unsure")),
            }
        }
        if expected.is_empty() {
            set.problems
                .push(format!("{file}: a case needs `expected` verdicts"));
            continue;
        }
        if set.cases.iter().any(|c| c.name == name) {
            set.problems
                .push(format!("{file}: another case is already named {name}"));
            continue;
        }
        set.cases.push(Case {
            name,
            description: doc["description"].clone(),
            facts: doc["facts"].clone(),
            expected,
        });
    }
    if set.cases.is_empty() && set.problems.is_empty() {
        set.problems
            .push(format!("{}: no calibration cases", c.cases));
    } else if !set.cases.is_empty()
        && !set
            .cases
            .iter()
            .any(|c| c.expected.values().any(|v| v == "fail"))
    {
        set.problems.push(format!(
            "{}: no case expects a fail, so fail recall can't be measured",
            c.cases
        ));
    }
    for (file, doc) in yaml_files(&dir.join("runs"), parse) {
        match doc {
            Ok(d) if !assessor_id(&d["assessor"]).is_empty() => set.runs.push((file, d)),
            Ok(_) => set
                .problems
                .push(format!("runs/{file}: a run needs `assessor.name`")),
            Err(e) => set.problems.push(format!("runs/{file}: {e}")),
        }
    }
    set
}

/// The criteria a case asks about, by their current names, in the rubric's order.
pub fn asked(r: &Rubric, case: &Case) -> Vec<String> {
    r.criteria
        .iter()
        .filter(|c| case.expected.contains_key(identity(c)))
        .map(|c| c.name.clone())
        .collect()
}

/// The run's verdict per `(case, criterion identity)`, or what it left unanswered.
fn answers(r: &Rubric, cases: &[Case], run: &Value) -> Result<Answers, Vec<String>> {
    let mut got = BTreeMap::new();
    let mut missing = Vec::new();
    for case in cases {
        let given = &run["answers"][&case.name];
        let mut by_identity = BTreeMap::new();
        for (k, v) in given.as_object().into_iter().flatten() {
            if let (Some(id), Some(v)) = (criterion(r, k), verdict(v)) {
                by_identity.insert(id, v.to_owned());
            }
        }
        for id in case.expected.keys() {
            match by_identity.get(id) {
                Some(v) => {
                    got.insert((case.name.clone(), id.clone()), v.clone());
                }
                None => missing.push(format!("{}/{id}", case.name)),
            }
        }
    }
    if missing.is_empty() {
        Ok(got)
    } else {
        Err(missing)
    }
}

/// Gwet's AC1 between two raters over `pass`, `fail` and `unsure`: `(pa - pe) / (1 - pe)`, where `pe` is
/// `Σ π(1 - π) / (Q - 1)` and `π` is a verdict's share of both raters' answers. Unlike Cohen's
/// kappa it stays stable when one verdict dominates, as `pass` does in most rubrics.
pub fn ac1(pairs: &[(&str, &str)]) -> Option<f64> {
    if pairs.is_empty() {
        return None;
    }
    let n = pairs.len() as f64;
    let agree = pairs.iter().filter(|(a, b)| a == b).count() as f64 / n;
    let q = VERDICTS.len() as f64;
    let pe = VERDICTS
        .iter()
        .map(|v| {
            let share = pairs
                .iter()
                .map(|(a, b)| u8::from(a == v) + u8::from(b == v))
                .map(f64::from)
                .sum::<f64>()
                / (2.0 * n);
            share * (1.0 - share)
        })
        .sum::<f64>()
        / (q - 1.0);
    Some((agree - pe) / (1.0 - pe))
}

fn round(x: Option<f64>) -> Value {
    x.map_or(Value::Null, |x| json!((x * 1000.0).round() / 1000.0))
}

/// Each assessor's measures on the calibration set, keyed by [`assessor_id`]: runs counted and
/// set aside, agreement, fail recall, stability and whether it is qualified.
pub fn score(r: &Rubric, c: &Calibration, set: &Set) -> BTreeMap<String, Value> {
    let current = rubric_hash(r);
    let (min_agreement, min_recall, min_stability) = c.bars();
    let mut by: BTreeMap<String, (Vec<Answers>, Vec<String>)> = BTreeMap::new();
    for (file, run) in &set.runs {
        let entry = by.entry(assessor_id(&run["assessor"])).or_default();
        if run["rubricHash"].as_str() != Some(current.as_str()) {
            entry
                .1
                .push(format!("{file}: answered another version of the rubric"));
            continue;
        }
        match answers(r, &set.cases, run) {
            Ok(a) => entry.0.push(a),
            Err(missing) => entry
                .1
                .push(format!("{file}: unanswered {}", missing.join(", "))),
        }
    }
    let expected: BTreeMap<(String, String), &str> = set
        .cases
        .iter()
        .flat_map(|case| {
            case.expected
                .iter()
                .map(|(id, v)| ((case.name.clone(), id.clone()), v.as_str()))
        })
        .collect();
    by.into_iter()
        .map(|(id, (runs, set_aside))| {
            let pairs: Vec<(&str, &str)> = runs
                .iter()
                .flat_map(|run| run.iter().map(|(k, v)| (v.as_str(), expected[k])))
                .collect();
            let agreement = ac1(&pairs);
            let fails: Vec<_> = pairs.iter().filter(|(_, want)| *want == "fail").collect();
            let recall = (!fails.is_empty()).then(|| {
                fails.iter().filter(|(got, _)| *got == "fail").count() as f64 / fails.len() as f64
            });
            let stability = stability(&runs);
            let qualified = agreement.is_some_and(|a| a >= min_agreement)
                && recall.is_some_and(|x| x >= min_recall)
                && stability.is_none_or(|s| s >= min_stability);
            let measured = json!({
                "runs": runs.len(), "setAside": set_aside, "agreement": round(agreement),
                "failRecall": round(recall), "stability": round(stability), "qualified": qualified,
            });
            (id, measured)
        })
        .collect()
}

/// The share of pairs of runs that agree on a case and criterion, over every pair; none with
/// fewer than two runs.
fn stability(runs: &[Answers]) -> Option<f64> {
    let (mut agree, mut total) = (0usize, 0usize);
    for (i, a) in runs.iter().enumerate() {
        for b in &runs[i + 1..] {
            for (k, v) in a {
                total += 1;
                agree += usize::from(b.get(k) == Some(v));
            }
        }
    }
    (total > 0).then(|| agree as f64 / total as f64)
}

/// The assessor ids qualified on `r`, or `None` when `r` has no calibration.
pub fn qualified(portal_dir: &Path, r: &Rubric, parse: Parse) -> Option<BTreeSet<String>> {
    let c = r.calibration.as_ref()?;
    let set = read(portal_dir, r, c, parse);
    Some(
        score(r, c, &set)
            .into_iter()
            .filter(|(_, m)| m["qualified"] == true)
            .map(|(id, _)| id)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rubric() -> Rubric {
        serde_json::from_value(json!({"name": "r", "kind": "Thing",
            "calibration": {"cases": "cal"},
            "criteria": [
                {"name": "clear", "revision": 1, "question": "Clear?"},
                {"name": "honest", "replaces": ["truthful"], "revision": 1, "question": "Honest?"}]}))
        .unwrap()
    }

    fn json(text: &str) -> Result<Value, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    fn write(dir: &Path, file: &str, text: &str) {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }

    #[test]
    fn assessor_ids_name_harness_model_version_and_config() {
        let a = json!({"kind": "agent", "name": "claude-code", "model": "m1", "version": "2.1", "config": "skill@3"});
        assert_eq!(assessor_id(&a), "claude-code/m1@2.1#skill@3");
        assert_eq!(assessor_id(&json!({"name": "alice"})), "alice");
    }

    #[test]
    fn ac1_is_one_for_perfect_agreement_and_low_for_always_pass() {
        let perfect = [("pass", "pass"), ("fail", "fail"), ("pass", "pass")];
        assert_eq!(ac1(&perfect), Some(1.0));
        // An assessor that passes everything agrees on the passes but misses the fails.
        let lazy = [
            ("pass", "pass"),
            ("pass", "pass"),
            ("pass", "fail"),
            ("pass", "fail"),
        ];
        assert!(ac1(&lazy).unwrap() < 0.6, "{:?}", ac1(&lazy));
    }

    #[test]
    fn only_an_assessor_that_finds_the_fails_and_repeats_itself_qualifies() {
        let dir = std::env::temp_dir().join(format!("seikika-cal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let r = rubric();
        let hash = rubric_hash(&r);
        let case = |description: &str, expected: Value| {
            json!({"description": description, "expected": expected}).to_string()
        };
        write(
            &dir,
            "cal/good.yaml",
            &case(
                "A clear, honest page.",
                json!({"clear": "pass", "honest": "pass"}),
            ),
        );
        write(
            &dir,
            "cal/vague.yaml",
            &case(
                "A vague page.",
                json!({"clear": "fail", "truthful": "pass"}),
            ),
        );
        write(
            &dir,
            "cal/spin.yaml",
            &case(
                "A page that oversells.",
                json!({"clear": "pass", "honest": "fail"}),
            ),
        );
        let run = |name: &str, spin: &str| {
            json!({"assessor": {"kind": "agent", "name": name}, "rubricHash": hash, "answers": {
                "good": {"clear": "pass", "honest": "pass"},
                "vague": {"clear": "fail", "honest": "pass"},
                "spin": {"clear": "pass", "truthful": spin}}})
            .to_string()
        };
        write(&dir, "cal/runs/sharp-1.yaml", &run("sharp", "fail"));
        write(&dir, "cal/runs/sharp-2.yaml", &run("sharp", "fail"));
        // Finds one fail in one run and misses it in the other: unstable, and recall 0.5.
        write(&dir, "cal/runs/flaky-1.yaml", &run("flaky", "fail"));
        write(
            &dir,
            "cal/runs/flaky-2.yaml",
            &run("flaky", "pass").replace(r#""clear":"fail""#, r#""clear":"pass""#),
        );
        write(
            &dir,
            "cal/runs/old.yaml",
            &run("old", "fail").replace(&hash, "an-older-rubric"),
        );
        write(
            &dir,
            "cal/runs/partial.yaml",
            r#"{"assessor": {"name": "partial"}, "rubricHash": "x", "answers": {}}"#,
        );

        let set = read(&dir, &r, r.calibration.as_ref().unwrap(), &json);
        assert!(set.problems.is_empty(), "{:?}", set.problems);
        let scores = score(&r, r.calibration.as_ref().unwrap(), &set);
        assert_eq!(scores["sharp"]["qualified"], true, "{:?}", scores["sharp"]);
        assert_eq!(scores["sharp"]["stability"], 1.0);
        assert_eq!(scores["flaky"]["qualified"], false);
        assert_eq!(scores["flaky"]["failRecall"], 0.5);
        assert_eq!(scores["old"]["runs"], 0);
        assert_eq!(scores["old"]["qualified"], false);
        assert_eq!(
            qualified(&dir, &r, &json).unwrap(),
            BTreeSet::from(["sharp".to_owned()])
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_set_without_a_fail_or_with_an_unknown_criterion_is_reported() {
        let dir = std::env::temp_dir().join(format!("seikika-cal-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let r = rubric();
        write(
            &dir,
            "cal/a.yaml",
            r#"{"expected": {"clear": "pass", "fuzzy": "pass"}}"#,
        );
        let set = read(&dir, &r, r.calibration.as_ref().unwrap(), &json);
        assert_eq!(set.problems.len(), 2, "{:?}", set.problems);

        // A second case under the same name is refused, not merged.
        write(
            &dir,
            "cal/b.yaml",
            r#"{"case": "a", "expected": {"clear": "fail"}}"#,
        );
        let set = read(&dir, &r, r.calibration.as_ref().unwrap(), &json);
        assert!(
            set.problems.iter().any(|p| p.contains("already named a")),
            "{:?}",
            set.problems
        );
        assert_eq!(set.cases.len(), 1);

        // A calibration without cases says so.
        let empty = std::env::temp_dir().join(format!("seikika-cal-none-{}", std::process::id()));
        let set = read(&empty, &r, r.calibration.as_ref().unwrap(), &json);
        assert_eq!(set.problems, vec!["cal: no calibration cases"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
