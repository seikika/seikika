//! Read-only review of which independent expectations have observed rule outcomes.
mod file_types;
mod input;
mod markdown;

use super::{CATALOG, Entry};
use crate::PlanFormat;
use input::{Evidence, Profile, Subject};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct Options {
    #[command(subcommand)]
    command: Option<CoverageCommand>,
    /// Git checkout root.
    #[arg(default_value = ".")]
    root: PathBuf,
    /// Independent scope and subject mappings (default: checkout's .seikika/coverage.json).
    #[arg(long)]
    policy: Option<PathBuf>,
    /// Full 'seikika report -o json' from this checkout. Omit for discovery.
    #[arg(long)]
    report: Option<PathBuf>,
    /// Review one exact repository-relative path.
    #[arg(long)]
    path: Option<String>,
    /// Restrict to files changed since this Git revision, including untracked work.
    #[arg(long)]
    changed_since: Option<String>,
    /// Reviewer summary or versioned JSON with every path and rule outcome.
    #[arg(long, value_enum, default_value_t = PlanFormat::Md)]
    format: PlanFormat,
    /// Exit 1 when any enrolled subject lacks complete evaluation. Requires a policy and report.
    #[arg(long, requires = "report")]
    fail_on_gap: bool,
    /// Exit 1 for a type newly entering the policy’s review scope without a recorded tooling review.
    #[arg(long, requires = "changed_since", conflicts_with = "path")]
    fail_on_new_type: bool,
}

#[derive(clap::Subcommand)]
enum CoverageCommand {
    /// Compare completed check runs against each team's independent capability requirements.
    Runs(crate::coverage::Options),
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Applicability {
    role: String,
    source: String,
    files: Vec<String>,
}

#[derive(Serialize)]
struct Observation<'a> {
    scorecard: &'a str,
    subject: String,
    pointer: Option<String>,
    status: &'static str,
    rules: Option<&'a BTreeMap<String, String>>,
}

fn observation<'a>(
    card: &'a str,
    subject: String,
    pointer: Option<String>,
    evidence: Option<&'a Evidence>,
) -> Result<Observation<'a>, String> {
    let row = evidence.and_then(|r| r.scores.get(card)?.get(&subject));
    let rules = row.and_then(|r| r.rules.as_ref());
    if rules.is_some_and(|rs| {
        rs.values()
            .any(|v| !matches!(v.as_str(), "pass" | "fail" | "unknown" | "waived"))
    }) {
        return Err(format!("{card}/{subject}: unsupported rule outcome"));
    }
    let status = match (evidence, row, rules) {
        (None, _, _) => "unmeasured",
        (_, None, _) => "missing",
        (_, Some(r), _) if r.level == "skipped" => "skipped",
        (_, _, Some(rs)) if !rs.is_empty() && rs.values().all(|v| v != "unknown") => "evaluated",
        _ => "unknown",
    };
    Ok(Observation {
        scorecard: card,
        subject,
        pointer,
        status,
        rules,
    })
}

fn matches(patterns: &[Regex], path: &str) -> bool {
    patterns.iter().any(|g| g.is_match(path))
}

#[derive(Serialize)]
struct FileRow<'a> {
    path: &'a str,
    recommendations: Vec<&'a str>,
    observations: Vec<Observation<'a>>,
    excluded: BTreeSet<&'a str>,
}

fn assignments<'a>(
    root: &Path,
    row: &mut FileRow<'a>,
    policy: &'a Profile,
    evidence: Option<&'a Evidence>,
) -> Result<(), String> {
    let mut definitions = None;
    let mut seen = BTreeSet::new();
    for selection in policy
        .selections
        .iter()
        .filter(|s| matches(&s.files, row.path))
    {
        if matches(&selection.exclude, row.path) {
            row.excluded.insert(&selection.card);
            continue;
        }
        let ids: Vec<_> = match &selection.subject {
            Subject::Path(prefix) => vec![(format!("{prefix}{}", row.path), None)],
            Subject::Definition(prefix) => {
                if definitions.is_none() {
                    let bytes = std::fs::read(root.join(row.path))
                        .map_err(|e| format!("{}: {e}", row.path))?;
                    let doc: Value = serde_norway::from_slice(&bytes)
                        .map_err(|e| format!("{}: {e}", row.path))?;
                    definitions = Some(crate::authoring::definitions(&doc, &policy.portal));
                }
                definitions
                    .iter()
                    .flatten()
                    .filter(|(id, _)| id.starts_with(prefix))
                    .map(|(id, ptr)| (id.clone(), Some(ptr.clone())))
                    .collect()
            }
        };
        for (id, pointer) in ids {
            if seen.insert((&selection.card, id.clone())) {
                row.observations
                    .push(observation(&selection.card, id, pointer, evidence)?);
            }
        }
    }
    for o in &row.observations {
        row.excluded.remove(o.scorecard);
    }
    Ok(())
}

#[derive(Default, Serialize)]
struct Counts {
    expected: usize,
    evaluated: usize,
    #[serde(rename = "withFailures")]
    with_failures: usize,
}

fn file_rows<'a>(
    root: &Path,
    paths: &'a [String],
    catalog: &'a [Entry],
    profile: Option<&'a Profile>,
    evidence: Option<&'a Evidence>,
) -> Result<Vec<FileRow<'a>>, String> {
    let mut candidates = Vec::new();
    for entry in catalog {
        if let Some(a) = &entry.applicability {
            candidates.push((entry.name.as_str(), input::patterns(&a.files)?));
        }
    }
    let mut rows = Vec::with_capacity(paths.len());
    for path in paths {
        let recommendations = candidates
            .iter()
            .filter(|(_, patterns)| matches(patterns, path))
            .map(|(name, _)| *name)
            .collect();
        let mut row = FileRow {
            path,
            recommendations,
            observations: vec![],
            excluded: BTreeSet::new(),
        };
        if let Some(p) = profile {
            assignments(root, &mut row, p, evidence)?;
        }
        rows.push(row);
    }
    Ok(rows)
}

fn summarize<'a>(rows: &[FileRow<'a>]) -> Result<(Counts, BTreeMap<&'a str, Counts>), String> {
    let mut identities = BTreeSet::new();
    let mut totals = Counts::default();
    let mut cards = BTreeMap::<&str, Counts>::new();
    for o in rows.iter().flat_map(|r| &r.observations) {
        if !identities.insert((o.scorecard, &o.subject)) {
            return Err(format!(
                "{}: duplicate subject {} on multiple files",
                o.scorecard, o.subject
            ));
        }
        let failed = o.rules.is_some_and(|rs| rs.values().any(|v| v == "fail"));
        for counts in [cards.entry(o.scorecard).or_default(), &mut totals] {
            counts.expected += 1;
            counts.evaluated += usize::from(o.status == "evaluated");
            counts.with_failures += usize::from(failed);
        }
    }
    Ok((totals, cards))
}

fn tool_report(
    opts: &Options,
    inventory: &input::Inventory,
    catalog: &[Entry],
    rows: &[FileRow<'_>],
) -> Result<Value, String> {
    let files = if inventory.base.is_some() || opts.path.is_some() {
        input::inventory(&opts.root, None, None)?.paths
    } else {
        inventory.paths.clone()
    };
    let tree = super::Tree {
        root: opts.root.clone(),
        files,
        texts: Default::default(),
    };
    let providers = super::providers::discover(&tree);
    let mut tools = BTreeMap::new();
    for (entry, commands) in catalog.iter().zip(tree.commands(catalog)) {
        let Some(a) = &entry.applicability else {
            continue;
        };
        let mut matched = rows
            .iter()
            .filter(|r| r.recommendations.contains(&entry.name.as_str()));
        let Some(example) = matched.next() else {
            continue;
        };
        let signals = super::found_with_providers(entry, &tree, commands, None, &providers)
            .map(|f| f.evidence)
            .unwrap_or_default();
        tools.insert(&entry.name, json!({
            "signals":signals, "role":a.role, "patterns":a.files, "source":a.source,
            "about":entry.about, "guidance":entry.note, "example":example.path, "count":1 + matched.count()
        }));
    }
    Ok(json!(tools))
}

fn build(opts: &Options) -> Result<(Value, bool), String> {
    let inventory = input::inventory(
        &opts.root,
        opts.changed_since.as_deref(),
        opts.path.as_deref(),
    )?;
    let profile = input::profile(&opts.root, opts.policy.as_ref())?;
    if (opts.fail_on_gap || opts.report.is_some()) && profile.is_none() {
        return Err("a score report needs a coverage policy with expected subjects".into());
    }
    let report = opts
        .report
        .as_ref()
        .map(|p| input::report(p, profile.as_ref()))
        .transpose()?;
    let evidence = report.as_ref().map(|(r, _)| r);
    if evidence.is_some_and(|r| r.source_revision != inventory.head || r.fixtures) {
        return Err(
            "supply a checkout report for the inventory revision, produced without --fixtures"
                .into(),
        );
    }
    let catalog: Vec<Entry> = serde_norway::from_str(CATALOG).map_err(|e| e.to_string())?;
    let rows = file_rows(
        &opts.root,
        &inventory.paths,
        &catalog,
        profile.as_ref(),
        evidence,
    )?;
    let (counts, scorecards) = summarize(&rows)?;
    let without = rows.iter().filter(|r| r.observations.is_empty()).count();
    let candidate_only = rows
        .iter()
        .filter(|r| r.observations.is_empty() && !r.recommendations.is_empty())
        .count();
    let tools = tool_report(opts, &inventory, &catalog, &rows)?;
    let file_types = file_types::review(
        &opts.root,
        inventory.base.as_deref(),
        &rows,
        profile.as_ref(),
    )?;
    let gap = (opts.fail_on_gap && counts.expected != counts.evaluated)
        || (opts.fail_on_new_type
            && file_types
                .values()
                .any(|t| t.introduced == Some(true) && t.review.is_none()));
    Ok((
        json!({
            "format":"seikika-standards-coverage/v1",
            "head":inventory.head, "base":inventory.base, "path":opts.path,
            "policy":profile.as_ref().map(|p|json!({"portal":p.portal,"digest":p.digest})),
            "evidence":report.as_ref().map(|(r,h)|json!({"snapshot":r.snapshot,"digest":h,"portal":r.portal,"skippedConnectors":r.skipped_connectors,"sourceRevision":r.source_revision})),
            "summary":{"files":rows.len(),"withAssignment":rows.len()-without,"withoutAssignment":without,"candidateOnly":candidate_only,"expected":counts.expected,"evaluated":counts.evaluated,"withFailures":counts.with_failures},
            "scorecards":scorecards,"tools":tools,"fileTypes":file_types,"files":rows
        }),
        gap,
    ))
}

pub(crate) fn run(opts: Options) -> ExitCode {
    if let Some(CoverageCommand::Runs(run)) = opts.command {
        return crate::coverage::run(run);
    }
    match build(&opts) {
        Ok((doc, gap)) => {
            match opts.format {
                PlanFormat::Md => print!("{}", markdown::render(&doc)),
                PlanFormat::Json => println!(
                    "{}",
                    serde_json::to_string_pretty(&doc).expect("JSON document")
                ),
            }
            ExitCode::from(u8::from(gap))
        }
        Err(e) => {
            eprintln!("standards coverage: {e}");
            ExitCode::from(2)
        }
    }
}
