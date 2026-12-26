//! `seikika assess`: the push model for judgement (docs/design/scorecards-for-scorecards.md §6).
//! Seikika holds no model keys and calls no model. A developer's own coding agent reads a brief
//! (`brief`), writes an assessment file, and Seikika validates it (`check`) and reads it as data —
//! from the portal's `assessments/` directory through a connector, or pushed to a server
//! (`submit`).

mod calibrate;
mod findings;
mod frozen;
mod impact;
mod queue;
mod run;

pub use calibrate::{Calibrate, calibrate};
pub use findings::{Findings, findings};
pub(crate) use frozen::{
    FrozenDocuments, freeze_documents, validate_assessment_records, validate_frozen_documents,
};
pub use impact::{Impact, impact};

use seikika_api::assess;
use seikika_connect::assessment::checkout_root;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

type AssessmentKey = (String, String);

struct AssessmentFile {
    path: String,
    doc: Value,
}

/// CLI options for assessment validation and the scoped work queue.
#[derive(clap::Args)]
pub struct Check {
    #[command(flatten)]
    replay: crate::report::portable::Replay,
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    portal: PathBuf,
    /// Use the portal's fixtures instead of running its connectors.
    #[arg(long)]
    fixtures: bool,
    /// Connectors not to run (comma-separated), e.g. a slow runner.
    #[arg(long, value_delimiter = ',')]
    skip: Vec<String>,
    /// Fail when a recorded assessment or review in scope is stale.
    #[arg(long)]
    require_fresh: bool,
    /// Fail unless a nonempty campaign scope has applicable rubrics and every subject meets.
    #[arg(long, requires_all = ["campaign", "queue"])]
    require_meets: bool,
    /// Output: md (default) or json.
    #[arg(short = 'o', long, default_value = "md", value_parser = ["md", "json"])]
    output: String,
    /// Limit the result to this rubric.
    #[arg(long)]
    rubric: Option<String>,
    /// Limit the result to a subject ID. Repeat to select multiple subjects.
    #[arg(long = "entity")]
    entities: Vec<String>,
    /// Read one subject ID per line from a file. Blank lines and comments are ignored.
    #[arg(long)]
    entity_file: Option<PathBuf>,
    /// Limit the result to the subjects of a campaign.
    #[arg(long)]
    campaign: Option<String>,
    /// Print the unresolved work, grouped by its next action.
    #[arg(long)]
    queue: bool,
    /// Limit the queue to this many items (default: 20).
    #[arg(long, requires = "queue", value_parser = clap::value_parser!(u32).range(1..))]
    limit: Option<u32>,
    /// Show only work with this next action.
    #[arg(long, requires = "queue", value_parser = ["assess", "repair", "collect-evidence", "independent-review", "hand-off-review"])]
    action: Option<String>,
    /// Add a brief to each eligible item using the same collected snapshot.
    #[arg(long, requires = "queue")]
    with_briefs: bool,
    /// Include the original subject's current brief for review repairs and evidence requests.
    #[arg(long, requires = "with_briefs")]
    with_primary_briefs: bool,
    /// In JSON queues, emit each brief rubric once, keyed by name.
    #[arg(long, requires = "with_briefs")]
    share_rubrics: bool,
    /// Named reviewer to check for conflicts with original assessors.
    #[arg(long, requires = "queue")]
    reviewer: Option<String>,
    /// Write a JSON run record with input, output, and version digests.
    #[arg(long)]
    run_manifest: Option<PathBuf>,
}

fn fail(m: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {m}");
    ExitCode::from(2)
}

/// The entity body `assess::brief` expects, from derived state.
fn entity_body(d: &seikika_derive::Derived, id: &str) -> Option<Value> {
    let e = d.entities.get(id)?;
    Some(json!({"id": id, "kind": e.kind, "fields": e.fields}))
}

/// Print the brief for `entity` (markdown for an agent, or JSON) from the portal's current state.
pub fn brief(
    replay: &crate::report::portable::Replay,
    portal: &Path,
    entity: &str,
    rubric: Option<&str>,
    fixtures: bool,
    skip: &[String],
    output: &str,
) -> ExitCode {
    let mut trace = crate::report::portable::Trace::default();
    let (root, m, d) = match replay.load(portal, skip, fixtures, &mut trace) {
        Ok(Some((root, m, inputs))) => {
            let d = crate::report::derive_live(&m, &inputs);
            (root, m, d)
        }
        Ok(None) => match crate::report::live(portal, fixtures, skip) {
            Ok(x) => x,
            Err(e) => return fail(e),
        },
        Err(e) => return fail(e),
    };
    let Some(mut body) = entity_body(&d, entity) else {
        return fail(format!("no entity {entity}"));
    };
    let files = source_documents(&root, &m, &trace, replay);
    // The root judges grain; give it the measured agreement it would otherwise have to count.
    if body["kind"] == "Portal" {
        body["fields"]["rollUps"] = json!(crate::model::roll_ups(&files, &m, &d));
    }
    let brief = assess::brief(&m, &body, rubric).map(|mut b| {
        if let Some(r) = m.rubrics.iter().find(|r| b["rubric"]["name"] == r.name)
            && let Some(input) = trace.for_subject(entity, &d.entities[entity], r)
        {
            b["observationTrace"] = input;
        }
        if let Some((_, name)) = entity.split_once('/')
            && let Some(pins) = seikika_connect::assessment::package::pins(
                &m,
                body["kind"].as_str().unwrap_or_default(),
                name,
                b["rubric"]["name"].as_str().unwrap_or_default(),
            )
        {
            b["definitionReview"] = pins;
        }
        let previous = files.into_iter().find_map(|(_, doc)| {
            doc.ok()
                .filter(|d| d["entity"] == entity && d["rubric"] == b["rubric"]["name"])
        });
        if let Some(previous) = previous {
            assess::carry_findings(&m, &mut b, &previous);
        }
        b
    });
    match brief {
        Ok(b) if output == "json" => {
            println!("{}", seikika_derive::pyjson::pretty(&b));
            ExitCode::SUCCESS
        }
        Ok(b) => {
            println!("{}", assess::markdown(&b));
            if let Some(input) = b.get("observationTrace") {
                println!("Verified inputs: {input}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

/// Effective assessments, including opted-in package reviews with local precedence.
pub(crate) fn assessment_files(
    root: &Path,
    manifest: &seikika_model::Manifest,
) -> Vec<(String, Result<Value, String>)> {
    documents(root, manifest, false)
}

/// Assessments maintained by this portal, including its shared rubric directories.
/// The publisher owns the refresh of any reviews shipped with a package.
pub(crate) fn local_documents(
    root: &Path,
    manifest: &seikika_model::Manifest,
    offline: bool,
) -> Vec<(String, Result<Value, String>)> {
    use seikika_connect::files::{walk, walk_disk};
    let list = if offline { walk_disk } else { walk };
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let dirs = std::iter::once("assessments").chain(
        manifest
            .portal
            .assessment_directories
            .values()
            .map(String::as_str),
    );
    for dir in dirs {
        for rel in list(&root.join(dir)) {
            if !(rel.ends_with(".yaml") || rel.ends_with(".yml") || rel.ends_with(".json")) {
                continue;
            }
            let path = root.join(dir).join(&rel);
            if seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())) {
                files.push((
                    if dir.starts_with("package:") {
                        format!("./{}/{rel}", dir.trim_end_matches('/'))
                    } else {
                        format!("{}/{rel}", dir.trim_end_matches('/'))
                    },
                    read_file(&path),
                ));
            }
        }
    }
    files
}

fn source_documents(
    root: &Path,
    m: &seikika_model::Manifest,
    trace: &crate::report::portable::Trace,
    replay: &crate::report::portable::Replay,
) -> Vec<(String, Result<Value, String>)> {
    match &trace.frozen {
        Some(frozen) => frozen.files(),
        None => documents(root, m, replay.digest().is_some()),
    }
}

fn documents(
    root: &Path,
    manifest: &seikika_model::Manifest,
    offline: bool,
) -> Vec<(String, Result<Value, String>)> {
    let mut files = local_documents(root, manifest, offline);
    let local: BTreeSet<_> = files
        .iter()
        .filter_map(|(_, doc)| doc.as_ref().ok())
        .map(seikika_connect::assessment::external_id)
        .collect();
    match seikika_connect::assessment::package::reviews(manifest) {
        Ok(reviews) => {
            for review in reviews {
                if !local.contains(&seikika_connect::assessment::external_id(&review.document)) {
                    files.push((review.source, Ok(review.document)));
                }
            }
        }
        Err(e) => files.push(("package reviews".into(), Err(e))),
    }
    files
}

fn read_file(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_norway::from_str::<Value>(&text).map_err(|e| e.to_string())
}

/// A valid assessment file and the subject it judges. A current assessment's quotes
/// must hold at collection (D01M92BWVDKYNJ0Z8V319RV4E96); a stale one's may have moved
/// with the change that made it stale, so staleness reports it instead.
fn checked_file(
    m: &seikika_model::Manifest,
    d: &seikika_derive::Derived,
    doc: Result<Value, String>,
    quotes: impl FnOnce(&Value) -> Vec<String>,
) -> Result<(AssessmentKey, Value), Vec<String>> {
    let doc = doc.map_err(|e| vec![e])?;
    let problems = assess::problems(m, &doc);
    if !problems.is_empty() {
        return Err(problems);
    }
    let name = doc["rubric"].as_str().unwrap_or_default();
    let id = doc["entity"].as_str().unwrap_or_default();
    let subject = d
        .entities
        .get(id)
        .ok_or_else(|| vec![format!("no entity {id}")])?;
    let rubric = assess::rubric(m, &subject.kind, Some(name)).map_err(|e| vec![e])?;
    if !assess::applies(rubric, &subject.fields) {
        return Err(vec![format!("rubric {name} does not apply to {id}")]);
    }
    let (subject_changed, rubric_changed) =
        version_changes(subject.fields.get(rubric.subject()), rubric, &doc);
    if !subject_changed && !rubric_changed {
        let unverified = quotes(&doc);
        if !unverified.is_empty() {
            return Err(unverified);
        }
    }
    Ok(((name.to_owned(), id.to_owned()), doc))
}

/// Compare the two version inputs separately: the subject's hash, and whether any criterion is
/// due under the current rubric. Legacy assessments can bind only the subject.
fn version_changes(
    current_subject: Option<&Value>,
    rubric: &seikika_model::manifest::Rubric,
    doc: &Value,
) -> (bool, bool) {
    (
        current_subject.and_then(Value::as_str).is_none()
            || current_subject != Some(&doc["subjectHash"]),
        !seikika_connect::assessment::due_criteria(rubric, doc).is_empty(),
    )
}

/// One entity's state against one rubric.
fn status(
    fields: &Map<String, Value>,
    rubric: &seikika_model::manifest::Rubric,
    a: Option<&Value>,
    id: &str,
) -> Value {
    let Some(a) = a else {
        return json!({"entity": id, "state": "missing"});
    };
    let r = seikika_connect::assessment::record(a, None);
    let (subject_changed, rubric_changed) =
        version_changes(fields.get(rubric.subject()), rubric, a);
    let stale = if rubric.lifecycle.is_empty() {
        subject_changed || rubric_changed
    } else {
        rubric.criteria.iter().any(|criterion| {
            let pin = assess::criterion_input(rubric, criterion, id, fields);
            let recorded = seikika_connect::assessment::verdict_for(criterion, a)
                .and_then(|row| row["inputHash"].as_str());
            pin.is_none() || pin.as_deref() != recorded
        })
    };
    let state = if stale { "stale" } else { "fresh" };
    json!({"entity": id, "state": state, "verdict": r["verdict"],
           "failing": r["failing"], "unsure": r["unsure"], "at": a["at"]})
}

/// Read the matching record even when it was moved away from the suggested brief path.
fn review_document(
    root: &Path,
    manifest: &seikika_model::Manifest,
    rubric: &str,
    id: &str,
    expected: &str,
) -> Result<Option<AssessmentFile>, (String, Vec<String>)> {
    let mut record = None;
    for (path, parsed) in assessment_files(root, manifest) {
        let matches = parsed
            .as_ref()
            .is_ok_and(|doc| doc["entity"] == id && doc["rubric"] == rubric);
        if !matches && path != expected {
            continue;
        }
        let doc = parsed.map_err(|e| (path.clone(), vec![e]))?;
        let mut problems = assess::problems(manifest, &doc);
        if !matches {
            problems.push("assessment identifies another subject or rubric".into());
        }
        if record.is_some() {
            problems.push("duplicate assessment for this subject and rubric".into());
        }
        if !problems.is_empty() {
            return Err((path, problems));
        }
        record = Some(AssessmentFile { path, doc });
    }
    Ok(record)
}

/// Look up a working-tree review against the subject and rubric used by `assess check`.
pub(crate) fn local_review(
    root: &Path,
    manifest: &seikika_model::Manifest,
    rubric: &seikika_model::manifest::Rubric,
    entity: &seikika_derive::Entity,
    id: &str,
) -> Value {
    let path = assess::assessment_path(manifest, &rubric.name, id);
    if !assess::applies(rubric, &entity.fields) {
        return json!({"rubric":rubric.name,"state":"not-applicable","verdict":null});
    }
    let record = match review_document(root, manifest, &rubric.name, id, &path) {
        Ok(record) => record,
        Err((path, errors)) => {
            return json!({
                "rubric": rubric.name, "state": "invalid", "verdict": null, "file": path, "errors": errors
            });
        }
    };
    let doc = record.as_ref().map(|f| &f.doc);
    let subject = entity.fields.get(rubric.subject());
    let mut review = status(&entity.fields, rubric, doc, id);
    review["rubric"] = json!(rubric.name);
    review["subjectHash"] = json!(subject);
    review["file"] = json!(record.as_ref().map_or(path.as_str(), |f| &f.path));
    review["recordedVerdict"] = review["verdict"].clone();
    if review["state"] != "fresh" {
        review["verdict"] = Value::Null;
    }
    if subject.and_then(Value::as_str).is_none() {
        review["blockedOn"] = json!(format!(
            "collect the required inputs for `{}` before reviewing",
            rubric.subject()
        ));
    }
    if let Some(doc) = doc {
        review["assessor"] = doc["assessor"].clone();
        review["criteria"] = doc["verdicts"].clone();
    }
    review
}

fn check_error(
    options: &Check,
    started: std::time::Instant,
    stage: &str,
    connector: Option<&str>,
    error: impl std::fmt::Display,
) -> ExitCode {
    if let Err(write_error) = run::write_failure(options, started, stage, connector) {
        eprintln!("error: {write_error}");
    }
    fail(error)
}

struct LocalAssessments {
    by_key: BTreeMap<AssessmentKey, AssessmentFile>,
    invalid: BTreeMap<String, Vec<String>>,
    digest: Option<String>,
}

fn local_assessments(
    root: &Path,
    m: &seikika_model::Manifest,
    d: &seikika_derive::Derived,
    options: &Check,
    trace: &crate::report::portable::Trace,
) -> LocalAssessments {
    let files = source_documents(root, m, trace, &options.replay);
    let record_run = options.run_manifest.is_some();
    let digest = record_run.then(|| run::json_digest(&files));
    let checkout = trace.frozen.is_none().then(|| checkout_root(root));
    let mut by_key = BTreeMap::new();
    let mut invalid = BTreeMap::new();
    for (path, doc) in files {
        // Package citations have already been checked against the pinned package root.
        let package = path.starts_with("package:");
        // A partial snapshot can omit the reserved definition inventory. Never
        // materialize absent subjects from the package or report them as local orphans.
        if package
            && doc.as_ref().is_ok_and(|value| {
                !d.entities
                    .contains_key(value["entity"].as_str().unwrap_or_default())
            })
        {
            continue;
        }
        let quotes = |doc: &Value| match (&trace.frozen, &checkout) {
            _ if package => Vec::new(),
            (Some(frozen), _) => frozen.quote_problems(&path),
            (None, Some(root)) => seikika_connect::assessment::quote_problems(doc, root),
            _ => vec!["missing quote checks".into()],
        };
        match checked_file(m, d, doc, quotes) {
            Ok((key, doc)) => match by_key.entry(key) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(AssessmentFile { path, doc });
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    let (rubric, subject) = entry.key();
                    invalid.insert(
                        path,
                        vec![format!("duplicate assessment for {rubric} on {subject}")],
                    );
                }
            },
            Err(problems) => {
                invalid.insert(path, problems);
            }
        }
    }
    LocalAssessments {
        by_key,
        invalid,
        digest,
    }
}

fn attribution(
    row: &mut Value,
    file: Option<&AssessmentFile>,
    qualified: Option<&BTreeSet<String>>,
) {
    if let Some(file) = file.filter(|f| f.path.starts_with("package:")) {
        row["packageReview"] = json!(file.path);
    }
    if let Some(doc) = file.map(|f| &f.doc) {
        let who = seikika_connect::calibration::assessor_id(&doc["assessor"]);
        if let Some(ids) = qualified {
            row["qualified"] = json!(ids.contains(&who));
        }
        row["assessorId"] = json!(who);
    }
}

fn check_report(
    options: &Check,
    root: &Path,
    m: &seikika_model::Manifest,
    d: &seikika_derive::Derived,
    files: &LocalAssessments,
    trace: &crate::report::portable::Trace,
) -> Result<(Value, u8), String> {
    let mut scope = queue::Scope::new(options, m, d)?;
    let mut rubrics = serde_json::Map::new();
    let mut work = Vec::new();
    let mut stale = false;
    for r in &m.rubrics {
        if !scope.rubric(r) {
            continue;
        }
        let rubric_hash = assess::rubric_hash(r);
        let qualified = match &trace.frozen {
            Some(frozen) => frozen.qualified.get(&r.name).cloned(),
            None => frozen::qualified(root, r),
        };
        let mut rows = Vec::new();
        for (id, entity) in &d.entities {
            if entity.kind != r.kind || !assess::applies(r, &entity.fields) || !scope.includes(id) {
                continue;
            }
            scope.matched.insert(id);
            let file = files.by_key.get(&(r.name.clone(), id.clone()));
            let mut row = status(&entity.fields, r, file.map(|f| &f.doc), id);
            attribution(&mut row, file, qualified.as_ref());
            if let Some(input) = trace.for_subject(id, entity, r) {
                row["observationTrace"] = input;
            }
            stale |= row["state"] == "stale";
            if options.queue {
                work.extend(queue::pending(r, entity, file, row, &rubric_hash, &scope));
            } else {
                rows.push(row);
            }
        }
        rubrics.insert(r.name.clone(), json!(rows));
    }
    scope.check_matches()?;
    let (report, scope_meets) = if options.queue {
        queue::report(options, m, d, &scope, work, files)
    } else {
        (json!({"rubrics": rubrics, "invalid": files.invalid}), false)
    };
    let code = u8::from(
        !files.invalid.is_empty()
            || options.require_fresh && stale
            || options.require_meets && !scope_meets,
    );
    Ok((report, code))
}

fn read_entity_file(options: &mut Check) -> Result<(), String> {
    let Some(path) = &options.entity_file else {
        return Ok(());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut entities = text
        .lines()
        .map(str::trim)
        .filter(|id| !id.is_empty() && !id.starts_with('#'))
        .peekable();
    if entities.peek().is_none() {
        return Err(format!(
            "{} contains no assessment subject IDs",
            path.display()
        ));
    }
    let mut seen: BTreeSet<_> = options.entities.iter().cloned().collect();
    options.entities.extend(entities.filter_map(|id| {
        let id = id.to_owned();
        seen.insert(id.clone()).then_some(id)
    }));
    Ok(())
}

/// Validate local assessment files and describe the scoped assessment work.
pub fn check(mut options: Check) -> ExitCode {
    let started = Instant::now();
    // Even an invalid scope or pin writes a failure manifest. Check aliases first.
    if let Some(output) = options.run_manifest.as_deref()
        && let Err(error) = options.replay.protect_output(output)
    {
        return fail(error);
    }
    if let Err(error) = check_scope(&mut options) {
        return check_error(&options, started, "scope", None, error);
    }
    let mut trace = crate::report::portable::Trace::default();
    let (root, m, inputs, skipped) = match check_inputs(&options, started, &mut trace) {
        Ok(inputs) => inputs,
        Err(code) => return code,
    };
    // The run manifest records every connector left out, not only those `--skip` names.
    options.skip = skipped;
    let options = &options;
    let collected = Instant::now();
    let d = crate::report::derive_live(&m, &inputs);
    let derived = Instant::now();
    let files = local_assessments(&root, &m, &d, options, &trace);
    let (report, code) = match check_report(options, &root, &m, &d, &files, &trace) {
        Ok(report) => report,
        Err(error) => return check_error(options, started, "scope", None, error),
    };
    let checked = Instant::now();
    let output = if options.output == "json" {
        format!("{}\n", seikika_derive::pyjson::pretty(&report))
    } else if options.queue {
        queue::markdown(&report)
    } else {
        check_markdown(&report)
    };
    let rendered = Instant::now();
    if let (Some(path), Some(files_hash)) = (&options.run_manifest, files.digest)
        && let Err(error) = run::write(
            path,
            run::Record {
                options,
                root: &root,
                manifest: &m,
                inputs: &inputs,
                files_hash,
                output: &output,
                campaign_progress: report.get("campaignProgress"),
                code,
                started,
                phases: run::Phases {
                    collected,
                    derived,
                    checked,
                    rendered,
                },
            },
        )
    {
        return fail(error);
    }
    print!("{output}");
    ExitCode::from(code)
}

fn check_inputs(
    options: &Check,
    started: Instant,
    trace: &mut crate::report::portable::Trace,
) -> Result<
    (
        PathBuf,
        seikika_model::Manifest,
        seikika_store::InputSnapshot,
        Vec<String>,
    ),
    ExitCode,
> {
    let plan = match crate::report::evidence::Plan::read(
        options.fixtures || options.run_manifest.is_some(),
    ) {
        Ok(plan) => plan,
        Err(error) => return Err(check_error(options, started, "evidence", None, error)),
    };
    let mut skipped = options.skip.clone();
    let (root, m, inputs) =
        match options
            .replay
            .load(&options.portal, &options.skip, options.fixtures, trace)
        {
            Ok(Some(inputs)) => inputs,
            Err(e) => return Err(check_error(options, started, "evidence", None, e)),
            Ok(None) => match crate::report::live_inputs_skipping(
                &options.portal,
                options.fixtures,
                &plan,
                &options.skip,
                |m| {
                    skipped = check_skip(options, m);
                    skipped.clone()
                },
            ) {
                Ok(inputs) => inputs,
                Err(error) => {
                    return Err(check_error(
                        options,
                        started,
                        error.stage,
                        error.connector.as_deref(),
                        error.message,
                    ));
                }
            },
        };
    Ok((root, m, inputs, skipped))
}

fn check_scope(options: &mut Check) -> Result<(), String> {
    if options.share_rubrics && options.output != "json" {
        return Err("--share-rubrics requires JSON output (-o json)".into());
    }
    read_entity_file(options)
}

/// The connectors `assess check` leaves out: those `--skip` names, and every in-image connector
/// the output doesn't need. A slow one, such as a runner that tests every crate, then costs
/// nothing when no rubric's subjects or versions come from it.
///
/// - A listing needs what its rubrics read. A queue also routes reviews by the facts of the
///   reserved connectors and names each subject's `path`.
/// - Briefs carry every field of the entity, and a computed one can turn wrong without its source,
///   so they run them all. The ones no rubric reads are named first, with the option to skip them.
/// - A campaign's progress and gate read scorecards, so it runs them all.
fn check_skip(options: &Check, m: &seikika_model::Manifest) -> Vec<String> {
    let mut skip = options.skip.clone();
    if options.fixtures || options.campaign.is_some() {
        return skip;
    }
    let Some(needed) = needed_connectors(m, options.queue) else {
        return skip;
    };
    let unneeded: Vec<String> = m
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image" && !needed.contains(&c.name))
        .filter(|c| !(options.queue && c.reserved) && !skip.contains(&c.name))
        .map(|c| c.name.clone())
        .collect();
    if unneeded.is_empty() {
        return skip;
    }
    if options.with_briefs {
        eprintln!(
            "seikika assess check: no rubric reads {}, but briefs can include \
             their facts. To save the time and do without those facts, and any computed from \
             them, add --skip {}",
            unneeded.join(", "),
            unneeded.join(",")
        );
        return skip;
    }
    eprintln!(
        "seikika assess check: not running {} (no rubric reads them)",
        unneeded.join(", ")
    );
    skip.extend(unneeded);
    skip
}

/// The connectors a rubric listing reads: those that create the entities of each rubric's kind
/// (`identityFrom`) and those that supply the fields its freshness depends on (the subject, the
/// scope field and each criterion's evidence fields), from the kind's `sources`. A computed field
/// needs what its expression reads. With `path`, also where a kind's `path` comes from.
///
/// Every rubric counts, whatever `--rubric` names, because each recorded assessment is checked
/// against its subject. `None` when the manifest can't tell (an undeclared field, or an expression
/// that reads related entities or an entity by index), so every connector runs.
fn needed_connectors(m: &seikika_model::Manifest, path: bool) -> Option<BTreeSet<String>> {
    let mut needed = BTreeSet::new();
    for r in &m.rubrics {
        let kind = m.kinds.iter().find(|k| k.name == r.kind)?;
        needed.extend(kind.identity_from.iter().filter_map(|id| connector_of(id)));
        let evidence = r
            .criteria
            .iter()
            .flat_map(|c| c.evidence_fields.iter().map(String::as_str));
        let path = (path && kind.fields.contains_key("path")).then_some("path");
        for field in std::iter::once(r.subject())
            .chain(r.scope_field.as_deref())
            .chain(path)
            .chain(evidence)
        {
            field_connectors(kind, field, 0, &mut needed)?;
        }
    }
    Some(needed)
}

fn connector_of(source: &str) -> Option<String> {
    source.strip_prefix("connector:").map(str::to_owned)
}

/// Add the connectors `field` of `kind` comes from; `None` when that can't be told.
fn field_connectors(
    kind: &seikika_model::manifest::Kind,
    field: &str,
    depth: u8,
    needed: &mut BTreeSet<String>,
) -> Option<()> {
    let declared = kind.fields.get(field)?;
    let Some(expr) = &declared.computed else {
        let sources = kind
            .sources
            .fields
            .get(field)
            .unwrap_or(&kind.sources.default);
        needed.extend(sources.iter().filter_map(|s| connector_of(s)));
        return Some(());
    };
    if depth > 8
        || ["inbound", "outbound", "related", "entity["]
            .iter()
            .any(|w| expr.contains(w))
    {
        return None;
    }
    for read in entity_reads(expr) {
        // `entity.meta.inReview` is the extension field `meta.inReview`, else a nested value.
        let name = if kind.fields.contains_key(read) {
            read
        } else {
            read.split('.').next().unwrap_or(read)
        };
        field_connectors(kind, name, depth + 1, needed)?;
    }
    Some(())
}

/// The `entity.<name>` and `entity.<namespace>.<name>` paths an expression reads.
fn entity_reads(expr: &str) -> Vec<&str> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut reads = Vec::new();
    for (at, _) in expr.match_indices("entity.") {
        if expr[..at].chars().next_back().is_some_and(word) {
            continue;
        }
        let rest = &expr[at + "entity.".len()..];
        let mut end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
        if rest[end..].starts_with('.') {
            let after = &rest[end + 1..];
            let more = after.find(|c: char| !word(c)).unwrap_or(after.len());
            end += 1 + more;
        }
        reads.push(&rest[..end]);
    }
    reads
}

fn check_markdown(report: &Value) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for (name, rows) in report["rubrics"].as_object().into_iter().flatten() {
        let rows = rows.as_array().cloned().unwrap_or_default();
        let count = |st: &str| rows.iter().filter(|r| r["state"] == st).count();
        let _ = writeln!(
            s,
            "## {name}: {} fresh, {} stale, {} missing",
            count("fresh"),
            count("stale"),
            count("missing")
        );
        for r in rows.iter().filter(|r| r["state"] != "missing") {
            if let Some(source) = r["packageReview"].as_str() {
                let _ = writeln!(s, "Package author review `{source}`");
            }
            let issues: Vec<String> = ["failing", "unsure"]
                .iter()
                .filter_map(|k| {
                    let l = r[*k].as_array().filter(|l| !l.is_empty())?;
                    Some(format!(
                        "{k}: {}",
                        l.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                })
                .collect();
            let unqualified = if r["qualified"] == false {
                format!(
                    " · assessor `{}` not qualified (seikika assess calibrate)",
                    r["assessorId"].as_str().unwrap_or("")
                )
            } else {
                String::new()
            };
            let _ = writeln!(
                s,
                "- {} `{}` {}{}{unqualified}",
                r["state"].as_str().unwrap_or(""),
                r["entity"].as_str().unwrap_or(""),
                r["verdict"].as_str().unwrap_or(""),
                if issues.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", issues.join("; "))
                }
            );
        }
    }
    for (file, problems) in report["invalid"].as_object().into_iter().flatten() {
        let _ = writeln!(s, "✗ {file}");
        for p in problems.as_array().into_iter().flatten() {
            let _ = writeln!(s, "  - {}", p.as_str().unwrap_or(""));
        }
    }
    s
}

/// `seikika assess refresh` options.
pub struct Refresh {
    pub portal: PathBuf,
    pub entity: String,
    pub rubric: Option<String>,
    pub by: String,
    pub fixtures: bool,
    pub skip: Vec<String>,
}

/// Re-pin an existing assessment to the entity's current version, for someone who re-read the
/// sources and found every verdict still holds. The verdicts are kept; `subjectHash`,
/// `rubricHash` and `at` are updated and `by` joins `contributors`, so the change is attributed
/// and the assessment's own review goes stale. Rubrics that pin each criterion (`lifecycle`) are
/// refused: their due criteria need judging again.
pub fn refresh(o: &Refresh) -> ExitCode {
    let by = o.by.trim();
    if by.is_empty() {
        return fail("--by must name who re-checked the verdicts");
    }
    let (root, m, d) = match crate::report::live(&o.portal, o.fixtures, &o.skip) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let Some(body) = entity_body(&d, &o.entity) else {
        return fail(format!("no entity {}", o.entity));
    };
    let b = match assess::brief(&m, &body, o.rubric.as_deref()) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    let rubric = b["rubric"]["name"].as_str().unwrap_or_default();
    if m.rubrics
        .iter()
        .any(|r| r.name == rubric && !r.lifecycle.is_empty())
    {
        return fail(format!(
            "{rubric} pins each criterion's evidence; brief {} and judge the due criteria again",
            o.entity
        ));
    }
    let path = root.join(b["file"].as_str().unwrap_or_default());
    let Ok(text) = std::fs::read_to_string(&path) else {
        return fail(format!(
            "no assessment at {}; write one with `seikika assess brief`",
            path.display()
        ));
    };
    let subject = b["subjectHash"].as_str().unwrap_or_default();
    let rubric_hash = b["rubricHash"].as_str().unwrap_or_default();
    let updated = repinned(
        &text,
        subject,
        rubric_hash,
        &seikika_derive::utc_ymd_today(),
        by,
    );
    if updated == text {
        println!("{} is already current", path.display());
        return ExitCode::SUCCESS;
    }
    let doc = match serde_norway::from_str::<Value>(&updated) {
        Ok(doc) => doc,
        Err(e) => return fail(format!("{}: {e}", path.display())),
    };
    let mut problems = seikika_api::assess::problems(&m, &doc);
    // A re-pin claims every verdict still holds; a quote that moved says one may not.
    problems.extend(seikika_connect::assessment::quote_problems(
        &doc,
        &checkout_root(&root),
    ));
    if !problems.is_empty() {
        return fail(format!("{}: {}", path.display(), problems.join("; ")));
    }
    if let Err(e) = std::fs::write(&path, updated) {
        return fail(format!("{}: {e}", path.display()));
    }
    println!(
        "refreshed {} to subjectHash {subject}; verdicts unchanged, {by} recorded as a contributor",
        path.display()
    );
    ExitCode::SUCCESS
}

/// The assessment text with its top-level version keys re-pinned and `by` among `contributors`,
/// leaving every other line (verdicts, comments, layout) as written. A refresh that changes no
/// version leaves the text unchanged.
fn repinned(text: &str, subject: &str, rubric_hash: &str, today: &str, by: &str) -> String {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| top(line, key))
            .map(|v| v.trim_matches('"').to_owned())
    };
    if value("subjectHash").as_deref() == Some(subject)
        && value("rubricHash").as_deref() == Some(rubric_hash)
    {
        return text.to_owned();
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut names = contributors(&lines);
    if !names.iter().any(|n| n == by) {
        names.push(by.to_owned());
    }
    // Flow style while it fits on one 80-column line, as YAML formatters keep it; a block list after.
    let items: Vec<String> = names.iter().map(|n| flow_scalar(n)).collect();
    let flow = format!("contributors: [{}]", items.join(", "));
    let contributors_line = if flow.len() <= 80 {
        flow
    } else {
        std::iter::once("contributors:".to_owned())
            .chain(items.iter().map(|n| format!("  - {n}")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let has_rubric_hash = lines.iter().any(|l| top(l, "rubricHash").is_some());
    let has_contributors = lines.iter().any(|l| top(l, "contributors").is_some());
    let mut out = Vec::with_capacity(lines.len() + 2);
    let mut in_contributors = false;
    for line in lines {
        if in_contributors {
            if line.trim_start().starts_with("- ") && line.starts_with([' ', '-']) {
                continue;
            }
            in_contributors = false;
        }
        if top(line, "subjectHash").is_some() {
            out.push(format!("subjectHash: {}", flow_scalar(subject)));
            if !has_rubric_hash {
                out.push(format!("rubricHash: {}", flow_scalar(rubric_hash)));
            }
        } else if top(line, "rubricHash").is_some() {
            out.push(format!("rubricHash: {}", flow_scalar(rubric_hash)));
        } else if top(line, "at").is_some() {
            if !has_contributors {
                out.push(contributors_line.clone());
            }
            out.push(format!("at: {today}"));
        } else if let Some(rest) = top(line, "contributors") {
            in_contributors = rest.is_empty();
            out.push(contributors_line.clone());
        } else {
            out.push(line.to_owned());
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The value of a top-level `key:` line, trimmed.
fn top<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)
        .and_then(|rest| rest.strip_prefix(':'))
        .map(str::trim)
}

/// The names in a top-level `contributors:` key, written as a flow or a block sequence.
fn contributors(lines: &[&str]) -> Vec<String> {
    let Some(at) = lines.iter().position(|l| l.starts_with("contributors:")) else {
        return Vec::new();
    };
    let mut block = String::from(lines[at]);
    for line in &lines[at + 1..] {
        if !(line.trim_start().starts_with("- ") && line.starts_with([' ', '-'])) {
            break;
        }
        block.push('\n');
        block.push_str(line);
    }
    serde_norway::from_str::<Value>(&block)
        .ok()
        .and_then(|v| v["contributors"].as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// A name as a YAML flow-sequence item, quoted when plain style would change its meaning.
fn flow_scalar(name: &str) -> String {
    // A plain scalar YAML would read as a number, boolean or null must be quoted to stay a
    // string: a hex hash such as `892756835991` or `1234e5678901` is all digits or a float.
    let typed = name.parse::<f64>().is_ok()
        || matches!(
            name.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~"
        );
    let plain = !typed
        && !name.is_empty()
        && !name.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@`".contains(c) || c.is_whitespace())
        && !name.contains([',', '[', ']', '{', '}', '#'])
        && !name.contains(": ")
        && !name.ends_with([':', ' ']);
    if plain {
        name.to_owned()
    } else {
        serde_json::to_string(name).unwrap_or_default()
    }
}

/// `seikika assess submit` options.
pub struct Submit {
    pub portal: PathBuf,
    pub files: Vec<PathBuf>,
    pub url: String,
    pub connector: String,
    pub token: Option<String>,
}

/// Validate assessment files against the portal's rubrics and push them to `/v1/ingest` as
/// `assessment` records of a remote connector.
pub fn submit(o: &Submit) -> ExitCode {
    let src = match seikika_model::load::load(&o.portal) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let m = match crate::portal::manifest_from(&src) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let mut lines = Vec::new();
    let mut submitted = BTreeSet::new();
    for f in &o.files {
        let doc = match read_file(f) {
            Ok(d) => d,
            Err(e) => return fail(format!("{}: {e}", f.display())),
        };
        let problems = assess::problems(&m, &doc);
        if !problems.is_empty() {
            return fail(format!("{}: {}", f.display(), problems.join("; ")));
        }
        if let Some(r) = m.rubrics.iter().find(|r| doc["rubric"] == r.name.as_str()) {
            let due = seikika_connect::assessment::due_criteria(r, &doc);
            if !due.is_empty() {
                return fail(format!(
                    "{}: the rubric changed since the brief; answer {} again",
                    f.display(),
                    due.join(", ")
                ));
            }
        }
        let external_id = seikika_connect::assessment::external_id(&doc);
        if !submitted.insert(external_id.clone()) {
            return fail(format!(
                "{}: duplicate assessment {external_id}",
                f.display()
            ));
        }
        let rec = json!({"type": "record", "kind": "assessment",
            "externalId": external_id,
            "data": seikika_connect::assessment::record(&doc, None)});
        lines.push(rec.to_string());
    }
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let mut req = reqwest::Client::new()
            .post(format!("{}/v1/ingest", o.url.trim_end_matches('/')))
            .header("content-type", "application/x-ndjson")
            .body(lines.join("\n"));
        req = match &o.token {
            Some(t) => req.bearer_auth(t),
            None => req.header("x-seikika-connector", &o.connector), // dev servers only
        };
        match req.send().await {
            Ok(r) if r.status().is_success() => {
                let v: Value = r.json().await.unwrap_or_default();
                println!(
                    "{} assessment(s) → input version {}",
                    lines.len(),
                    v["input_version"]
                );
                ExitCode::SUCCESS
            }
            Ok(r) => {
                eprintln!("{} {}", r.status(), r.text().await.unwrap_or_default());
                ExitCode::FAILURE
            }
            Err(e) => fail(e),
        }
    })
}

#[cfg(test)]
mod skill_review_tests {
    use super::*;

    #[test]
    fn only_a_current_review_can_supply_the_skills_verdict() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let manifest: seikika_model::Manifest = serde_json::from_value(json!({
            "apiVersion":"seikika.com/v1alpha1",
            "portal":{"name":"demo","owner":"group:team","seikika":"0.1","assessmentDirectories":{"quality":"reviews"}},
            "kinds":[],
            "rubrics":[{"name":"quality","kind":"Guide","scopeField":"applies","requireRubricHash":true,
                        "criteria":[{"name":"accurate","question":"Is the example accurate?"}]}]
        })).unwrap();
        let rubric = &manifest.rubrics[0];
        let mut entity = seikika_derive::Entity {
            kind: "Guide".into(),
            fields: json!({"hash":"0123456789ab","applies":false})
                .as_object()
                .unwrap()
                .clone(),
            inbound: Default::default(),
            provenance: Default::default(),
            records: Vec::new(),
        };
        let review =
            |e: &seikika_derive::Entity| local_review(root, &manifest, rubric, e, "guide:a");
        assert_eq!(review(&entity)["state"], "not-applicable");
        entity.fields.insert("applies".into(), json!(true));
        assert_eq!(review(&entity)["state"], "missing");
        let dir = root.join("reviews");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("moved.yaml");
        let mut doc = json!({
            "apiVersion":"seikika.com/assessment/v1","entity":"guide:a","rubric":"quality",
            "subjectHash":"0123456789ab","rubricHash":assess::rubric_hash(rubric),
            "assessor":{"kind":"agent","name":"test"},"at":"2026-11-28",
            "verdicts":[{"criterion":"accurate","verdict":"unsure","reason":"Await executable evidence.","suggestion":"Supply a receipt."}]
        });
        for verdict in ["unsure", "fail", "pass"] {
            doc["verdicts"][0]["verdict"] = json!(verdict);
            std::fs::write(&path, doc.to_string()).unwrap();
            let current = review(&entity);
            assert_eq!(current["state"], "fresh");
            assert_eq!(current["verdict"], verdict);
            assert_eq!(current["file"], "reviews/moved.yaml");
        }
        entity.fields.insert("hash".into(), Value::Null);
        let stale = review(&entity);
        assert_eq!(stale["state"], "stale");
        assert!(stale["verdict"].is_null());
        assert_eq!(stale["recordedVerdict"], "pass");
        assert!(stale["blockedOn"].is_string());
        std::fs::copy(&path, dir.join("another.yaml")).unwrap();
        let duplicate = review(&entity);
        assert_eq!(duplicate["state"], "invalid");
        assert!(duplicate["verdict"].is_null());
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::*;

    const FLOW: &str = "apiVersion: seikika.com/assessment/v1\nentity: crate:demo\nrubric: crate-design\nsubjectHash: aaaaaaaaaaaa\nrubricHash: old\nassessor: {kind: agent, name: first}\ncontributors: [Codex release 0.5 assessor]\nat: 2026-11-01\nverdicts:\n  - criterion: useful\n    verdict: pass\n    reason: >-\n      It cites src/lib.rs. # kept\nsummary: kept\n";

    #[test]
    fn a_hash_yaml_would_read_as_a_number_stays_a_string() {
        for subject in ["892756835991", "1234e5678901"] {
            let out = repinned(FLOW, subject, "new", "2026-12-02", "claude-code");
            let doc: serde_json::Value = serde_norway::from_str(&out).unwrap();
            assert_eq!(doc["subjectHash"], subject, "{out}");
        }
        let plain = repinned(FLOW, "bbbbbbbbbbbb", "new", "2026-12-02", "claude-code");
        assert!(plain.contains("subjectHash: bbbbbbbbbbbb\n"), "{plain}");
    }

    #[test]
    fn repins_versions_and_attributes_without_touching_verdicts() {
        let out = repinned(FLOW, "bbbbbbbbbbbb", "new", "2026-12-02", "claude-code");
        assert!(
            out.contains("subjectHash: bbbbbbbbbbbb\nrubricHash: new\n"),
            "{out}"
        );
        assert!(
            out.contains(
                "contributors: [Codex release 0.5 assessor, claude-code]\nat: 2026-12-02\n"
            ),
            "{out}"
        );
        let verdicts = |t: &str| t[t.find("verdicts:").unwrap()..].to_owned();
        assert_eq!(verdicts(&out), verdicts(FLOW));
        let doc: Value = serde_norway::from_str(&out).unwrap();
        assert_eq!(doc["assessor"]["name"], "first");
        // Refreshing again by the same person adds nothing.
        let again = repinned(&out, "cccccccccccc", "new", "2026-12-03", "claude-code");
        assert_eq!(again.matches("claude-code").count(), 1);
    }

    #[test]
    fn a_long_contributor_list_is_written_as_a_block() {
        let long = FLOW.replace(
            "[Codex release 0.5 assessor]",
            "[Codex release 0.5 assessor, Codex release contract reviewer]",
        );
        let out = repinned(&long, "bbbbbbbbbbbb", "new", "2026-12-02", "claude-code");
        assert!(
            out.contains("contributors:\n  - Codex release 0.5 assessor\n  - Codex release contract reviewer\n  - claude-code\nat: "),
            "{out}"
        );
    }

    #[test]
    fn a_current_assessment_is_left_as_written() {
        assert_eq!(
            repinned(FLOW, "aaaaaaaaaaaa", "old", "2026-12-02", "x"),
            FLOW
        );
    }

    #[test]
    fn block_assessor_and_contributors_stay_valid_yaml() {
        let block = "entity: crate:demo\nsubjectHash: \"aaaaaaaaaaaa\"\nassessor:\n  kind: agent\n  name: first\ncontributors:\n  - one\n  - \"two: second\"\nat: 2026-11-01\nverdicts: []\n";
        let out = repinned(block, "bbbbbbbbbbbb", "new", "2026-12-02", "me, myself");
        let doc: Value = serde_norway::from_str(&out).unwrap_or_else(|e| panic!("{e}\n{out}"));
        assert_eq!(doc["assessor"]["name"], "first");
        assert_eq!(doc["rubricHash"], "new");
        assert_eq!(
            doc["contributors"],
            serde_json::json!(["one", "two: second", "me, myself"])
        );
        let none = "entity: crate:demo\nsubjectHash: a\nassessor:\n  kind: agent\nat: 2026-11-01\nverdicts: []\n";
        let doc: Value =
            serde_norway::from_str(&repinned(none, "b", "r", "2026-12-02", "me")).unwrap();
        assert_eq!(doc["contributors"], serde_json::json!(["me"]));
        assert_eq!(doc["assessor"]["kind"], "agent");
    }
}

#[cfg(test)]
mod check_skip_tests {
    use super::*;

    fn manifest(criterion_fields: &str, flag: &str) -> seikika_model::Manifest {
        let yaml = format!(
            "apiVersion: seikika.com/v1\nportal: {{name: t, owner: group:t, seikika: \">=0.1\"}}\nconnectors:\n  - {{name: files, package: builtin:workspace, runtime: in-image, records: [doc]}}\n  - {{name: slow, package: builtin:runner, runtime: in-image, records: [test]}}\nkinds:\n  - name: Doc\n    identityFrom: [connector:files]\n    fields:\n      hash: {{type: string}}\n      tests: {{type: object}}\n      inScope: {{type: boolean, computed: \"{flag}\"}}\n    sources:\n      default: [connector:files]\n      fields: {{tests: [connector:slow]}}\nrubrics:\n  - name: doc-review\n    kind: Doc\n    scopeField: inScope\n    criteria:\n      - {{name: clear, question: Is it clear?{criterion_fields}}}\n"
        );
        serde_norway::from_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"))
    }

    #[test]
    fn a_listing_needs_only_the_connectors_its_subjects_and_versions_come_from() {
        let m = manifest("", "entity.hash != ''");
        let needed = needed_connectors(&m, false).unwrap();
        assert_eq!(needed, BTreeSet::from(["files".to_owned()]));
    }

    #[test]
    fn evidence_fields_bring_in_their_connector() {
        let m = manifest(", evidenceFields: [hash, tests]", "entity.hash != ''");
        let needed = needed_connectors(&m, false).unwrap();
        assert_eq!(
            needed,
            BTreeSet::from(["files".to_owned(), "slow".to_owned()])
        );
        // A computed scope field needs what it reads.
        let m = manifest("", "has(entity.tests)");
        assert!(needed_connectors(&m, false).unwrap().contains("slow"));
    }

    #[test]
    fn a_queue_needs_the_connector_that_supplies_the_path() {
        let mut m = manifest("", "entity.hash != ''");
        let kind = m.kinds.iter_mut().find(|k| k.name == "Doc").unwrap();
        let tests = kind.fields["tests"].clone();
        kind.fields.insert("path".into(), tests);
        let slow = vec!["connector:slow".to_owned()];
        kind.sources.fields.insert("path".into(), slow);
        assert!(!needed_connectors(&m, false).unwrap().contains("slow"));
        assert!(needed_connectors(&m, true).unwrap().contains("slow"));
    }

    #[test]
    fn what_the_manifest_cannot_tell_runs_every_connector() {
        let m = manifest("", "inbound.reviews.size() > 0");
        assert_eq!(needed_connectors(&m, false), None);
        let m = manifest("", "entity['tests'] != null");
        assert_eq!(needed_connectors(&m, false), None);
        let m = manifest(", evidenceFields: [notDeclared]", "true");
        assert_eq!(needed_connectors(&m, false), None);
    }

    #[test]
    fn reads_plain_and_namespaced_entity_fields() {
        let reads = entity_reads("entity.portal == 'x' && entity.meta.inReview && myentity.y");
        assert_eq!(reads, ["portal", "meta.inReview"]);
        assert_eq!(entity_reads("size(entity.tags)"), ["tags"]);
    }
}
