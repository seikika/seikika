//! `seikika assess calibrate`: brief an assessor on a rubric's calibration cases, and score its
//! runs (D01M92BWVM0DGQ2WAM3F7CZGK53, docs/design/assessment-trust.md §6). The scoring is in
//! `seikika_connect::calibration`; this is the command around it.

use super::fail;
use super::impact::manifest;
use seikika_connect::assessment::rubric_hash;
use seikika_connect::calibration::{self, Set};
use seikika_model::manifest::{Calibration, Rubric};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// CLI options for `seikika assess calibrate`.
#[derive(clap::Args)]
pub struct Calibrate {
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    portal: PathBuf,
    /// The rubric (default: every rubric with `calibration`).
    #[arg(long)]
    rubric: Option<String>,
    /// Print the calibration brief for --rubric instead: its cases without their expected
    /// verdicts, and the run file to write.
    #[arg(long, requires = "rubric")]
    brief: bool,
    /// With --brief, brief an assessor that answers the rubric's checks (L1) instead of its
    /// criteria: each check to answer normal, abnormal or cant-tell.
    #[arg(long, requires = "brief")]
    checks: bool,
    /// Output: md (default) or json.
    #[arg(short = 'o', long, default_value = "md", value_parser = ["md", "json"])]
    output: String,
}

fn parse(text: &str) -> Result<Value, String> {
    serde_norway::from_str(text).map_err(|e| e.to_string())
}

fn portal_dir(portal: &Path) -> PathBuf {
    if portal.is_dir() {
        portal.to_path_buf()
    } else {
        portal.parent().unwrap_or(Path::new(".")).to_path_buf()
    }
}

/// The checks brief: each criterion's checks, the cases without expected verdicts, and a run
/// template keyed by case, criterion and check.
fn checks_brief(r: &Rubric, c: &Calibration, set: &Set) -> Value {
    let criteria: Vec<Value> = r
        .criteria
        .iter()
        .filter(|c| !c.checks.is_empty())
        .map(|c| {
            let checks: Vec<Value> = c
                .checks
                .iter()
                .map(|k| json!({"id": k.id, "ask": k.ask}))
                .collect();
            json!({"name": c.name, "question": c.question, "checks": checks})
        })
        .collect();
    let mut answers = String::new();
    let cases: Vec<Value> = set
        .cases
        .iter()
        .map(|case| {
            let names: Vec<String> = calibration::asked(r, case)
                .into_iter()
                .filter(|n| {
                    r.criteria
                        .iter()
                        .any(|c| &c.name == n && !c.checks.is_empty())
                })
                .collect();
            let _ = writeln!(answers, "  {}:", case.name);
            for name in &names {
                let _ = writeln!(answers, "    {name}:");
                let criterion = r.criteria.iter().find(|c| &c.name == name);
                for k in criterion.into_iter().flat_map(|c| &c.checks) {
                    let _ = writeln!(answers, "      {}:   # normal, abnormal or cant-tell", k.id);
                }
            }
            json!({"name": case.name, "description": case.description, "facts": case.facts,
                   "criteria": names})
        })
        .collect();
    let hash = calibration::checks_hash(r);
    let template = format!(
        "assessor: {{kind: agent, name: \"\", model: \"\", effort: \"\", config: \"\"}}\n\
         checksHash: \"{hash}\"\nat: \"\"\nchecks:\n{answers}"
    );
    json!({"rubric": r.name, "level": "L1", "criteria": criteria, "cases": cases,
           "checksHash": hash, "runs": format!("{}/runs/", c.cases.trim_end_matches('/')),
           "template": template})
}

/// The brief: criteria, cases without expected verdicts, and a run template.
fn brief(r: &Rubric, c: &Calibration, set: &Set) -> Value {
    let criteria: Vec<Value> = r
        .criteria
        .iter()
        .map(|c| json!({"name": c.name, "question": c.question, "guidance": c.guidance}))
        .collect();
    let mut answers = String::new();
    let cases: Vec<Value> = set
        .cases
        .iter()
        .map(|case| {
            let _ = writeln!(answers, "  {}:", case.name);
            for name in calibration::asked(r, case) {
                let _ = writeln!(answers, "    {name}:   # pass, fail or unsure");
            }
            json!({"name": case.name, "description": case.description, "facts": case.facts,
                   "criteria": calibration::asked(r, case)})
        })
        .collect();
    let hash = rubric_hash(r);
    let template = format!(
        "assessor: {{kind: agent, name: \"\", model: \"\", version: \"\", config: \"\"}}\n\
         rubricHash: \"{hash}\"\nat: \"\"\nanswers:\n{answers}"
    );
    json!({"rubric": r.name, "criteria": criteria, "cases": cases, "rubricHash": hash,
           "runs": format!("{}/runs/", c.cases.trim_end_matches('/')), "template": template})
}

fn brief_markdown(b: &Value) -> String {
    let intro = if b["level"] == "L1" {
        "Answer each check of each case from what this brief shows only: `normal` when the subject \
         is as the check asks, `abnormal` when it isn't (quote the text that shows it), `cant-tell` \
         when the brief doesn't show enough. Don't judge the criterion itself. The case files hold \
         the expected verdicts: don't open them."
    } else {
        "Answer each case as you would a real subject, from what this brief shows only. The case \
         files hold the expected verdicts: don't open them."
    };
    let mut s = format!(
        "# Calibrate on `{}`\n\n{intro}\n\n## Criteria\n\n",
        b["rubric"].as_str().unwrap_or_default()
    );
    for c in b["criteria"].as_array().into_iter().flatten() {
        let _ = writeln!(
            s,
            "- **{}**: {}",
            c["name"].as_str().unwrap_or_default(),
            c["question"].as_str().unwrap_or_default()
        );
        if let Some(g) = c["guidance"].as_str() {
            let _ = writeln!(s, "  {g}");
        }
        for k in c["checks"].as_array().into_iter().flatten() {
            let _ = writeln!(
                s,
                "  - `{}`: {}",
                k["id"].as_str().unwrap_or_default(),
                k["ask"].as_str().unwrap_or_default()
            );
        }
    }
    s.push_str("\n## Cases\n");
    for case in b["cases"].as_array().into_iter().flatten() {
        let _ = writeln!(s, "\n### {}\n", case["name"].as_str().unwrap_or_default());
        if let Some(d) = case["description"].as_str() {
            let _ = writeln!(s, "{d}\n");
        }
        if !case["facts"].is_null() {
            let facts = serde_json::to_string_pretty(&case["facts"]).unwrap_or_default();
            let _ = writeln!(s, "```json\n{facts}\n```");
        }
    }
    let _ = write!(
        s,
        "\n## Write it down\n\nSave one file per run under `{}`, named for you and the run, and \
         keep the hash. Two runs or more also measure how stable you are.\n\n```yaml\n{}```\n\n\
         Then run `{}`.\n",
        b["runs"].as_str().unwrap_or_default(),
        b["template"].as_str().unwrap_or_default(),
        b["score"].as_str().unwrap_or_default()
    );
    s
}

fn report_markdown(reports: &[Value]) -> String {
    let mut s = String::new();
    for rep in reports {
        let bars = &rep["bars"];
        let _ = writeln!(
            s,
            "## {}: {} cases\n\nBars: agreement (AC1) ≥ {}, fail recall ≥ {}, stability ≥ {}.\n",
            rep["rubric"].as_str().unwrap_or_default(),
            rep["cases"],
            bars["agreement"],
            bars["failRecall"],
            bars["stability"]
        );
        let assessors = rep["assessors"].as_object().cloned().unwrap_or_default();
        if assessors.is_empty() {
            s.push_str("No runs yet: `seikika assess calibrate --rubric NAME --brief`.\n");
        } else {
            s.push_str("| Assessor | Runs | Agreement | Fail recall | Stability | Mean tokens | Qualified |\n|---|---|---|---|---|---|---|\n");
            let measure = |v: &Value, none: &str| {
                if v.is_null() {
                    none.to_owned()
                } else {
                    v.to_string()
                }
            };
            let mut notes = Vec::new();
            for (id, m) in &assessors {
                let _ = writeln!(
                    s,
                    "| `{id}` | {} | {} | {} | {} | {} | {} |",
                    m["runs"],
                    measure(&m["agreement"], "none counted"),
                    measure(&m["failRecall"], "none counted"),
                    measure(&m["stability"], "one run"),
                    measure(&m["meanTokens"], "unknown"),
                    if m["qualified"] == true { "yes" } else { "no" }
                );
                for why in m["setAside"].as_array().into_iter().flatten() {
                    notes.push(format!(
                        "- `{id}` set aside {}",
                        why.as_str().unwrap_or_default()
                    ));
                }
            }
            if !notes.is_empty() {
                let _ = write!(s, "\n{}\n", notes.join("\n"));
            }
        }
        let checkers = rep["checkAssessors"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        if !checkers.is_empty() {
            let cb = &rep["checkBars"];
            let _ = writeln!(
                s,
                "\n### Check assessors (L1)\n\nBars: escalation recall ≥ {}, pass escalation ≤ {}, \
                 abstention ≤ {}, stability ≥ {}.\n\n\
                 | Assessor | Runs | Escalation recall | Pass escalation | Abstention | Stability | Mean tokens | Qualified |\n\
                 |---|---|---|---|---|---|---|---|",
                cb["escalationRecall"], cb["passEscalation"], cb["abstain"], bars["stability"]
            );
            let measure = |v: &Value, none: &str| {
                if v.is_null() {
                    none.to_owned()
                } else {
                    v.to_string()
                }
            };
            let mut notes = Vec::new();
            for (id, m) in &checkers {
                let _ = writeln!(
                    s,
                    "| `{id}` | {} | {} | {} | {} | {} | {} | {} |",
                    m["runs"],
                    measure(&m["escalationRecall"], "none counted"),
                    measure(&m["passEscalation"], "none counted"),
                    measure(&m["abstain"], "none counted"),
                    measure(&m["stability"], "one run"),
                    measure(&m["meanTokens"], "unknown"),
                    if m["qualified"] == true { "yes" } else { "no" }
                );
                for why in m["setAside"].as_array().into_iter().flatten() {
                    notes.push(format!(
                        "- `{id}` set aside {}",
                        why.as_str().unwrap_or_default()
                    ));
                }
            }
            if !notes.is_empty() {
                let _ = write!(s, "\n{}\n", notes.join("\n"));
            }
        }
        for p in rep["problems"].as_array().into_iter().flatten() {
            let _ = writeln!(s, "\n✗ {}", p.as_str().unwrap_or_default());
        }
        s.push('\n');
    }
    s
}

/// Run `seikika assess calibrate`: exits 1 when a case or run file is invalid.
pub fn calibrate(o: &Calibrate) -> ExitCode {
    let m = match manifest(&o.portal) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let dir = portal_dir(&o.portal);
    let rubrics: Vec<(&Rubric, &Calibration)> = m
        .rubrics
        .iter()
        .filter(|r| o.rubric.as_deref().is_none_or(|n| n == r.name))
        .filter_map(|r| Some((r, r.calibration.as_ref()?)))
        .collect();
    if rubrics.is_empty() {
        return fail(match &o.rubric {
            Some(n) => format!("rubric {n} has no `calibration`"),
            None => "no rubric has `calibration`".to_owned(),
        });
    }
    let print = |v: &Value, md: String| {
        if o.output == "json" {
            println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
        } else {
            print!("{md}");
        }
    };
    if o.brief {
        let (r, c) = rubrics[0];
        let set = calibration::read(&dir, r, c, &parse);
        if o.checks && r.criteria.iter().all(|c| c.checks.is_empty()) {
            return fail(format!("rubric {} has no criterion with `checks`", r.name));
        }
        let mut b = if o.checks {
            checks_brief(r, c, &set)
        } else {
            brief(r, c, &set)
        };
        b["score"] = json!(format!(
            "seikika assess calibrate {} --rubric {}",
            o.portal.display(),
            r.name
        ));
        print(&b, brief_markdown(&b));
        return ExitCode::from(u8::from(!set.problems.is_empty()));
    }
    let mut invalid = false;
    let reports: Vec<Value> = rubrics
        .iter()
        .map(|(r, c)| {
            let set = calibration::read(&dir, r, c, &parse);
            invalid |= !set.problems.is_empty();
            let (agreement, recall, stability) = c.bars();
            let (escalation, pass, abstain) = c.check_bars();
            json!({"rubric": r.name, "cases": set.cases.len(), "problems": set.problems,
                   "bars": {"agreement": agreement, "failRecall": recall, "stability": stability},
                   "assessors": calibration::score(r, c, &set),
                   "checkBars": {"escalationRecall": escalation, "passEscalation": pass,
                                 "abstain": abstain},
                   "checkAssessors": calibration::score_checks(r, c, &set)})
        })
        .collect();
    print(&json!(reports), report_markdown(&reports));
    ExitCode::from(u8::from(invalid))
}
