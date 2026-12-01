//! Stage-specific assessment plans. Planning never invokes an assessor.
mod index;
use seikika_api::assess;
use seikika_api::report::{ReportPublications, component_snapshot};
use seikika_model::manifest::{Criterion, Rubric};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Lifecycle operations available to package consumers.
#[derive(clap::Subcommand)]
pub enum Command {
    /// Evaluate the selected moment and explain each outstanding judgment.
    Plan(Plan),
}

/// Select the stage, subjects and presentation for a local evaluation.
#[derive(clap::Args)]
pub struct Plan {
    /// Lifecycle moment. Pre-commit evaluates the Git index in an isolated checkout.
    #[arg(long,value_parser=["pre-edit","draft","pre-commit","pre-pr","ci","audit"])]
    at: String,
    /// Portal manifest or directory.
    #[arg(long, default_value = ".")]
    portal: PathBuf,
    /// Limit judgments to this rubric.
    #[arg(long)]
    rubric: Option<String>,
    /// Limit results to this catalog entity.
    #[arg(long)]
    entity: Option<String>,
    /// Evaluate connector fixtures supplied by the portal.
    #[arg(long)]
    fixtures: bool,
    /// Skip these named connectors.
    #[arg(long, value_delimiter = ',')]
    skip: Vec<String>,
    /// Write a local portal containing the same assessment plan and catalog snapshot.
    #[arg(long)]
    web: Option<PathBuf>,
    /// Print a readable plan or machine-readable JSON.
    #[arg(short='o', long, default_value="md", value_parser=["md","json"])]
    output: String,
    /// Verify the staged tree materialized by the parent CLI process.
    #[arg(long, hide = true)]
    materialized_tree: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Obligation<'a> {
    rubric: &'a str,
    entity: &'a str,
    criterion: &'a str,
    enforcement: &'a str,
    state: &'static str,
    reason: &'static str,
    recorded_verdict: Option<String>,
    blocked: bool,
}

fn obligation<'a>(
    r: &'a Rubric,
    c: &'a Criterion,
    id: &'a str,
    fields: &Map<String, Value>,
    record: Option<&Value>,
    enforcement: &'a str,
) -> Obligation<'a> {
    let saved = record
        .and_then(|doc| doc["verdicts"].as_array())
        .and_then(|rows| rows.iter().find(|row| row["criterion"] == c.name));
    let current = assess::criterion_input(r, c, id, fields);
    let raw = saved.and_then(|row| row["verdict"].as_str());
    let (state, reason) = match (current, saved) {
        (None, _) => ("unknown", "a declared evidence field is missing"),
        (_, None) => ("due", "no recorded judgment for this criterion"),
        (Some(pin), Some(row)) if row["inputHash"].as_str() == Some(&pin) => {
            ("current", "criterion and declared evidence match")
        }
        (_, Some(row)) if row["inputHash"].is_null() => {
            ("due", "recorded judgment has no criterion fingerprint")
        }
        _ => ("due", "criterion or declared evidence changed"),
    };
    Obligation {
        rubric: &r.name,
        entity: id,
        criterion: &c.name,
        enforcement,
        state,
        reason,
        recorded_verdict: raw.map(str::to_owned),
        blocked: enforcement == "required" && (state != "current" || raw != Some("pass")),
    }
}

type Records = BTreeMap<(String, String), Value>;

fn records(
    root: &Path,
    m: &seikika_model::Manifest,
    expected: &BTreeMap<(String, String), String>,
) -> Result<Records, String> {
    let mut records = Records::new();
    let paths: BTreeMap<_, _> = expected.iter().map(|(key, path)| (path, key)).collect();
    for (path, doc) in crate::assess::assessment_files(root, m) {
        let key = doc.as_ref().ok().and_then(|d| {
            Some((
                d["rubric"].as_str()?.to_owned(),
                d["entity"].as_str()?.to_owned(),
            ))
        });
        if let Some(expected_key) = paths.get(&path) {
            if doc.is_ok() && key.as_ref() != Some(*expected_key) {
                return Err(format!(
                    "{path}: assessment identifies another rubric or entity"
                ));
            }
        } else if !key.as_ref().is_some_and(|k| expected.contains_key(k)) {
            continue;
        }
        let doc = doc.map_err(|e| format!("{path}: {e}"))?;
        let problems = seikika_connect::assessment::schema_problems(&doc);
        if !problems.is_empty() {
            return Err(format!("{path}: {}", problems.join(", ")));
        }
        let mut names = std::collections::BTreeSet::new();
        for row in doc["verdicts"].as_array().into_iter().flatten() {
            if !names.insert(row["criterion"].as_str()) {
                return Err(format!("{path}: duplicate criterion verdict"));
            }
        }
        let key = (
            doc["rubric"].as_str().unwrap().to_owned(),
            doc["entity"].as_str().unwrap().to_owned(),
        );
        if records.insert(key, doc).is_some() {
            return Err(format!(
                "{path}: duplicate assessment for rubric and entity"
            ));
        }
    }
    Ok(records)
}

fn deterministic(
    plan: &Plan,
    m: &seikika_model::Manifest,
    d: &seikika_derive::Derived,
    holds: &BTreeMap<(String, String, String), Vec<String>>,
) -> Vec<Value> {
    let mut rows = Vec::new();
    if plan.rubric.is_some() {
        return rows;
    }
    let advisory = crate::report::advisory(m);
    for card in &m.scorecards {
        let Some(policy) = card.lifecycle.get(&plan.at) else {
            continue;
        };
        let required = policy == "required" && !advisory.contains(&card.name);
        let start = rows.len();
        for (id, score) in d.scores.get(&card.name).into_iter().flatten() {
            if plan.entity.as_ref().is_some_and(|entity| entity != id) {
                continue;
            }
            for (rule, outcome) in score.rules.iter().flatten() {
                let held = outcome == "fail"
                    && holds.contains_key(&(card.name.clone(), id.clone(), rule.clone()));
                rows.push(json!({"enforcement":policy,"held":held,"scorecard":card.name,"entity":id,"rule":rule,"outcome":outcome,"blocked":required && !held && !matches!(outcome.as_str(),"pass"|"waived")}));
            }
            if score.rules.is_none() {
                rows.push(json!({"scorecard":card.name,"entity":id,"rule":null,"outcome":"skipped","blocked":false}));
            }
        }
        if rows.len() == start && plan.entity.is_none() {
            rows.push(json!({"scorecard":card.name,"entity":null,"rule":null,"outcome":"unknown","blocked":required}));
        }
    }
    rows
}

fn assessments<'a>(
    plan: &Plan,
    root: &Path,
    m: &'a seikika_model::Manifest,
    d: &'a seikika_derive::Derived,
) -> Result<(Vec<Obligation<'a>>, Vec<Value>), String> {
    let mut subjects = Vec::new();
    let mut missing = Vec::new();
    let mut expected = BTreeMap::new();
    for r in &m.rubrics {
        let Some(mode) = r.lifecycle.get(&plan.at) else {
            continue;
        };
        if plan.rubric.as_ref().is_some_and(|s| s != &r.name) {
            continue;
        }
        let start = subjects.len();
        for (id, e) in &d.entities {
            if e.kind != r.kind
                || plan.entity.as_ref().is_some_and(|s| s != id)
                || !assess::applies(r, &e.fields)
            {
                continue;
            }
            let key = (r.name.clone(), id.clone());
            expected.insert(key.clone(), assess::assessment_path(m, &r.name, id));
            subjects.push((key, r, mode, id, e));
        }
        if start == subjects.len() && plan.entity.is_none() {
            missing.push(json!({"rubric":r.name,"reason":"no applicable subjects observed","blocked":mode=="required"}));
        }
    }
    let records = records(root, m, &expected)?;
    let mut obligations = Vec::new();
    for (key, r, mode, id, e) in subjects {
        for c in &r.criteria {
            obligations.push(obligation(r, c, id, &e.fields, records.get(&key), mode));
        }
    }
    Ok((obligations, missing))
}

fn evaluate(
    plan: &Plan,
    portal: &Path,
    tree: Option<&str>,
    web: Option<&Path>,
) -> Result<Value, String> {
    let (root, m, d) = crate::report::live(portal, plan.fixtures, &plan.skip)?;
    let (obligations, missing) = assessments(plan, &root, &m, &d)?;
    use seikika_api::report::rebellion::{LocalDecisions, now};
    let holds = LocalDecisions::load(&root, now())?.holds(&m);
    let checks = deterministic(plan, &m, &d, &holds);
    if checks.is_empty()
        && obligations.is_empty()
        && missing.is_empty()
        && (plan.entity.is_some() || plan.rubric.is_some())
    {
        return Err("no matching subject and rubric assigned at this moment".into());
    }
    let blocked = checks.iter().any(|row| row["blocked"] == true)
        || obligations.iter().any(|o| o.blocked)
        || missing.iter().any(|row| row["blocked"] == true);
    let result = json!({"format":"seikika-lifecycle/v1","at":plan.at,"snapshot":d.snapshot,"indexTree":tree,"blocked":blocked,"obligations":obligations,"missingScopes":missing,"checks":checks});
    if let Some(dir) = web {
        let mut portal = component_snapshot(
            &m,
            &d,
            &Map::new(),
            &ReportPublications::load(&root, &m),
            Vec::new(),
        )?;
        portal["lifecycle"] = result.clone();
        crate::report::write_web_parts(dir, &portal.to_string())?;
    }
    Ok(result)
}

/// Evaluate a local plan and return the stage gate status.
pub fn run(Command::Plan(plan): Command) -> ExitCode {
    let eval = || {
        let web = plan
            .web
            .as_ref()
            .map(std::path::absolute)
            .transpose()
            .map_err(|e| e.to_string())?;
        if let Some(tree) = &plan.materialized_tree {
            index::verify_snapshot(&plan.at, tree, &plan.portal)?;
            evaluate(&plan, &plan.portal, Some(tree), web.as_deref())
        } else if plan.at == "pre-commit" {
            index::staged_plan(&plan, web.as_deref())
        } else {
            evaluate(&plan, &plan.portal, None, web.as_deref())
        }
    };
    let result = match eval() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if plan.output == "json" {
        println!("{}", seikika_derive::pyjson::pretty(&result))
    } else {
        println!("{} assessment plan", plan.at);
        for row in result["obligations"].as_array().into_iter().flatten() {
            println!(
                "{} · {}/{} · {} · {} ({}) · {}",
                row["entity"],
                row["rubric"],
                row["criterion"],
                row["state"],
                row["recordedVerdict"],
                row["enforcement"],
                row["reason"]
            );
        }
        for row in result["checks"].as_array().into_iter().flatten() {
            println!(
                "{} · {}/{} · {}",
                row["entity"], row["scorecard"], row["rule"], row["outcome"]
            );
        }
        for row in result["missingScopes"].as_array().into_iter().flatten() {
            println!("{}: {}", row["rubric"], row["reason"])
        }
        println!(
            "Gate: {}",
            if result["blocked"] == true {
                "blocked"
            } else {
                "pass"
            }
        );
    }
    ExitCode::from(u8::from(result["blocked"] == true))
}
