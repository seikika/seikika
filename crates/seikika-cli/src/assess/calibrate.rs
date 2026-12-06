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
    let mut s = format!(
        "# Calibrate on `{}`\n\nAnswer each case as you would a real subject, from what this brief \
         shows only. The case files hold the expected verdicts: don't open them.\n\n## Criteria\n\n",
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
         keep `rubricHash`. Two runs or more also measure how stable you are.\n\n```yaml\n{}```\n\n\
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
            s.push_str("| Assessor | Runs | Agreement | Fail recall | Stability | Qualified |\n|---|---|---|---|---|---|\n");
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
                    "| `{id}` | {} | {} | {} | {} | {} |",
                    m["runs"],
                    measure(&m["agreement"], "none counted"),
                    measure(&m["failRecall"], "none counted"),
                    measure(&m["stability"], "one run"),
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
        let mut b = brief(r, c, &set);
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
            json!({"rubric": r.name, "cases": set.cases.len(), "problems": set.problems,
                   "bars": {"agreement": agreement, "failRecall": recall, "stability": stability},
                   "assessors": calibration::score(r, c, &set)})
        })
        .collect();
    print(&json!(reports), report_markdown(&reports));
    ExitCode::from(u8::from(invalid))
}
