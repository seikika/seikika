//! Convert rubric assessments into catalog records for the portal.
//!
//! Assessments written to files and those pushed via `seikika assess submit` produce the same
//! `assessment` record. Validate the document against the [assessment schema] before passing it
//! to these helpers.
//!
//! [assessment schema]: https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/assessment.schema.json

use seikika_model::{Manifest, manifest::Rubric};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

/// Version of the rubric used to prepare an assessment. Documentation links can change without
/// invalidating a verdict.
///
/// A [revisioned] rubric is versioned by what its verdicts answer: each criterion's first name,
/// revision and evidence fields, with the rubric's kind, scope and subject. Rewording, renaming
/// and reordering keep its hash.
pub fn rubric_hash(r: &Rubric) -> String {
    if revisioned(r) {
        let mut criteria: Vec<_> = r
            .criteria
            .iter()
            .map(|c| json!([identity(c), c.revision, c.evidence_fields]))
            .collect();
        criteria.sort_by_key(Value::to_string);
        let key = json!(["rubric/v2", r.kind, r.scope_field, r.subject(), criteria]);
        return Sha256::digest(key.to_string())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    let mut definition = r.clone();
    definition.links.clear();
    definition.lifecycle.clear();
    // Calibration cases qualify assessors; they don't change what a verdict answers.
    definition.calibration = None;
    // Examples calibrate assessors; adding one doesn't change what a verdict answers.
    for criterion in &mut definition.criteria {
        criterion.examples.clear();
    }
    let body = serde_json::to_vec(&definition).expect("rubric serializes");
    Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Identify one judgment's policy, subject and declared evidence. Missing evidence cannot be pinned.
pub fn criterion_input(
    r: &Rubric,
    c: &seikika_model::manifest::Criterion,
    entity: &str,
    fields: &serde_json::Map<String, Value>,
) -> Option<String> {
    let names: Vec<&str> = if c.evidence_fields.is_empty() {
        vec![r.subject()]
    } else {
        c.evidence_fields.iter().map(String::as_str).collect()
    };
    let mut inputs = std::collections::BTreeMap::new();
    for name in names {
        let value = fields.get(name).filter(|value| !value.is_null())?;
        inputs.insert(name, value);
    }
    let key = match c.revision {
        // A revisioned criterion is pinned by what it asks, not how it is worded.
        Some(revision) => json!([
            "criterion/v2",
            r.name,
            r.kind,
            r.scope_field,
            entity,
            identity(c),
            revision,
            inputs
        ]),
        None => json!([
            "criterion/v1",
            r.name,
            r.kind,
            r.description,
            r.scope_field,
            entity,
            c.name,
            c.question,
            c.guidance,
            inputs
        ]),
    };
    Some(
        Sha256::digest(key.to_string())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

/// Whether a rubric versions its criteria one by one: every criterion has a `revision`
/// (D01M92BWVFY8EDK7BBMXPY80K1G). Its verdicts then record the revision they answered, rewording a
/// criterion keeps them, a new revision makes only that criterion due, and a renamed criterion
/// names what it `replaces`.
pub fn revisioned(r: &Rubric) -> bool {
    !r.criteria.is_empty() && r.criteria.iter().all(|c| c.revision.is_some())
}

/// The name a criterion was first given: the oldest name it replaces, else its own.
pub(crate) fn identity(c: &seikika_model::manifest::Criterion) -> &str {
    c.replaces.last().unwrap_or(&c.name)
}

/// The names a verdict for this criterion may carry: its own, then those it replaces.
fn answered_by(c: &seikika_model::manifest::Criterion) -> impl Iterator<Item = &str> {
    std::iter::once(c.name.as_str()).chain(c.replaces.iter().map(String::as_str))
}

/// The verdict that answers a criterion, under its name or a name it replaces.
pub fn verdict_for<'a>(
    c: &seikika_model::manifest::Criterion,
    doc: &'a Value,
) -> Option<&'a Value> {
    let rows = doc["verdicts"].as_array()?;
    answered_by(c).find_map(|name| rows.iter().find(|v| v["criterion"] == name))
}

/// The revision a verdict answered: the one it records, else the first.
fn answered_revision(v: &Value) -> u64 {
    v["revision"].as_u64().unwrap_or(1)
}

/// Criteria an assessment must answer again before its rubric is current for it.
///
/// For a [revisioned] rubric: a criterion with no verdict (one added since), a verdict of an
/// older revision, or, when the rubric requires quotes, a verdict that quotes nothing. Otherwise
/// every criterion when the assessment was made with another version of the rubric
/// (`rubricHash`, or none recorded where the rubric requires one), else none.
pub fn due_criteria(r: &Rubric, doc: &Value) -> Vec<String> {
    if !revisioned(r) {
        let older = doc["rubricHash"]
            .as_str()
            .map_or(r.require_rubric_hash, |pinned| pinned != rubric_hash(r));
        return if older {
            r.criteria.iter().map(|c| c.name.clone()).collect()
        } else {
            Vec::new()
        };
    }
    r.criteria
        .iter()
        .filter(|c| {
            verdict_for(c, doc).is_none_or(|v| {
                answered_revision(v) < u64::from(c.revision.unwrap_or(1))
                    || (r.require_quotes && v["quotes"].as_array().is_none_or(Vec::is_empty))
            })
        })
        .map(|c| c.name.clone())
        .collect()
}

/// The assessment with each verdict under a replaced name written under the current one, so
/// records, findings and reviews name criteria as the rubric does now.
pub fn canonical(r: &Rubric, doc: &Value) -> Value {
    let mut doc = doc.clone();
    for v in doc["verdicts"].as_array_mut().into_iter().flatten() {
        let Some(name) = v["criterion"].as_str() else {
            continue;
        };
        if let Some(c) = r
            .criteria
            .iter()
            .find(|c| c.replaces.iter().any(|old| old == name))
        {
            v["criterion"] = json!(c.name);
        }
    }
    doc
}

/// Problems with an assessment document against the schema and the portal's rubrics.
pub fn problems(m: &Manifest, doc: &Value) -> Vec<String> {
    let mut out = schema_problems(doc);
    out.extend(rubric_problems(m, doc));
    out.extend(crate::finding::problems(doc));
    out
}

/// Schema errors that prevent an assessment from being read as a record.
pub fn schema_problems(doc: &Value) -> Vec<String> {
    seikika_model::schema::errors(seikika_model::schema::assessment(), doc)
        .into_iter()
        .map(|(p, e)| format!("{}: {e}", if p.is_empty() { "/" } else { &p }))
        .collect()
}

/// Missing or unrecognized criteria relative to the current portal rubric.
///
/// An assessment pinned to an older version of the rubric (its `rubricHash` names another
/// definition) is stale, not wrong: it answered the criteria that rubric had. Its criteria are not
/// held to the current rubric, so editing a rubric reports its assessments as due instead of
/// failing every one of them in the change that edits it (D01M8Y571ZWW2ETYM027VJ8N5AX). A
/// duplicate verdict is wrong on any version.
pub fn rubric_problems(m: &Manifest, doc: &Value) -> Vec<String> {
    let Some(r) = m
        .rubrics
        .iter()
        .find(|r| Some(r.name.as_str()) == doc["rubric"].as_str())
    else {
        return vec![format!("unknown rubric {}", doc["rubric"])];
    };
    if revisioned(r) {
        return revisioned_problems(r, doc);
    }
    let older = doc["rubricHash"]
        .as_str()
        .is_some_and(|pinned| pinned != rubric_hash(r));
    let mut out = Vec::new();
    let mut named = BTreeSet::new();
    for n in doc["verdicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["criterion"].as_str())
    {
        if !named.insert(n) {
            out.push(format!("duplicate verdict for criterion {n}"));
        } else if !older && !r.criteria.iter().any(|c| c.name == n) {
            out.push(format!("{n} is not a criterion of {}", r.name));
        }
    }
    if older {
        return out;
    }
    for c in &r.criteria {
        if !named.contains(&c.name.as_str()) {
            out.push(format!("no verdict for criterion {}", c.name));
        }
    }
    if r.require_quotes {
        out.extend(unquoted(doc).into_iter().map(|n| {
            format!(
                "{n} quotes no evidence; rubric {} requires each verdict to quote what it rests on",
                r.name
            )
        }));
    }
    out
}

/// A revisioned rubric's assessment is wrong only in what no rubric edit explains: two verdicts
/// answering one criterion, or a verdict of a revision the criterion hasn't reached. A missing
/// criterion is due and a verdict for a removed one is retired; neither is an error, so editing a
/// rubric never invalidates the assessments made with it.
fn revisioned_problems(r: &Rubric, doc: &Value) -> Vec<String> {
    let rows = doc["verdicts"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    let mut named = BTreeSet::new();
    for n in rows.iter().filter_map(|v| v["criterion"].as_str()) {
        if !named.insert(n) {
            out.push(format!("duplicate verdict for criterion {n}"));
        }
    }
    for c in &r.criteria {
        let answers: Vec<_> = answered_by(c).filter(|n| named.contains(n)).collect();
        if answers.len() > 1 {
            out.push(format!(
                "{} has verdicts under {}; keep the one under {}",
                c.name,
                answers.join(" and "),
                c.name
            ));
        }
        let revision = u64::from(c.revision.unwrap_or(1));
        if let Some(v) = verdict_for(c, doc).filter(|v| answered_revision(v) > revision) {
            out.push(format!(
                "{} answers revision {} of {}, which is at revision {revision}",
                v["criterion"].as_str().unwrap_or_default(),
                answered_revision(v),
                c.name
            ));
        }
    }
    out
}

/// Criteria whose verdict quotes nothing.
fn unquoted(doc: &Value) -> Vec<String> {
    doc["verdicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["quotes"].as_array().is_none_or(Vec::is_empty))
        .filter_map(|v| v["criterion"].as_str().map(str::to_owned))
        .collect()
}

/// Something a reader can check. Without a repository (`root` is `None`, e.g. `assess submit`
/// before the files are at hand), the shape alone: a path with a directory or a file extension, a
/// decision or question id (`D71`, `Q10`, a `D01…` ULID), or a URL. With the repository, each
/// path or file name must exist, and each id must be one the repository has, so "good and/or bad"
/// or "in 2026" cites nothing.
fn cites(reason: &str, root: Option<&std::path::Path>) -> bool {
    static PATH: OnceLock<regex::Regex> = OnceLock::new();
    static NAME: OnceLock<regex::Regex> = OnceLock::new();
    static ID: OnceLock<regex::Regex> = OnceLock::new();
    let path =
        PATH.get_or_init(|| regex::Regex::new(r"/?[\w.-]+(?:/[\w.<>*-]+)+").expect("valid regex"));
    let name = NAME.get_or_init(|| {
        regex::Regex::new(
            r"\b[\w-]+\.(?:md|mdx|rs|ya?ml|json|ndjson|toml|sh|py|[cm]?js|ts|tsx|fga)\b",
        )
        .expect("valid regex")
    });
    let id = ID.get_or_init(|| {
        regex::Regex::new(r"\b(?:D01[0-9A-Z]{20,}|D\d{1,3}|Q\d{1,3})\b").expect("valid regex")
    });
    static URL: OnceLock<regex::Regex> = OnceLock::new();
    let url = URL.get_or_init(|| {
        regex::Regex::new(r"https?://[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+(?:[/:#?]\S*)?")
            .expect("valid regex")
    });
    if url.is_match(reason) {
        return true;
    }
    let Some(root) = root else {
        return path
            .find_iter(reason)
            .any(|m| m.as_str().contains('.') || m.as_str().matches('/').count() >= 2)
            || name.is_match(reason)
            || id.is_match(reason);
    };
    !cited_paths(reason, root).is_empty()
        || path
            .find_iter(reason)
            .any(|m| relative_citation(m.as_str()).is_some_and(|p| root.join(p).is_dir()))
        || id.find_iter(reason).any(|m| known_id(root, m.as_str()))
}

fn relative_citation(path: &str) -> Option<&std::path::Path> {
    let path = std::path::Path::new(path.trim_end_matches(['.', ',', ')', ':']));
    (!path.as_os_str().is_empty()
        && path.components().all(|part| {
            matches!(
                part,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }))
    .then_some(path)
}

/// The repository files a reason cites: paths that exist (trailing `.`, `,`, `)` or `:` and a
/// `:line` suffix dropped) and bare file names that exactly one file has, as repo-relative paths.
fn cited_paths(reason: &str, root: &std::path::Path) -> Vec<String> {
    static PATH: OnceLock<regex::Regex> = OnceLock::new();
    static NAME: OnceLock<regex::Regex> = OnceLock::new();
    let path =
        PATH.get_or_init(|| regex::Regex::new(r"/?[\w.-]+(?:/[\w.<>*-]+)+").expect("valid regex"));
    let name = NAME.get_or_init(|| {
        regex::Regex::new(
            r"\b[\w-]+\.(?:md|mdx|rs|ya?ml|json|ndjson|toml|sh|py|[cm]?js|ts|tsx|fga)\b",
        )
        .expect("valid regex")
    });
    let mut out = Vec::new();
    let explicit: Vec<_> = path.find_iter(reason).collect();
    for m in &explicit {
        if let Some(path) = relative_citation(m.as_str())
            && root.join(path).is_file()
        {
            out.push(path.to_string_lossy().trim_start_matches("./").to_owned());
        }
    }
    let names = file_names(root);
    for m in name.find_iter(reason) {
        if explicit
            .iter()
            .any(|path| path.start() <= m.start() && m.end() <= path.end())
        {
            continue;
        }
        if let Some([only]) = names.get(m.as_str()).map(Vec::as_slice) {
            out.push(only.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Where each file name occurs in the repository (outside build output and dependencies), read
/// once per root. A bare name cites a file only when exactly one file has it: `README.md` names
/// dozens. A nested repository is not this repository's, so its files don't make a citation
/// ambiguous: a directory with its own `.git`, such as a fetched example checkout, or with a
/// `.fleet.json`, the marker a fleet mirror leaves in place of `.git` (frontend-lint-fleet.md).
fn file_names(
    root: &std::path::Path,
) -> std::sync::Arc<std::collections::HashMap<String, Vec<String>>> {
    type Names = std::collections::HashMap<String, Vec<String>>;
    static CACHE: OnceLock<
        std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, std::sync::Arc<Names>>>,
    > = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache.lock().expect("cache lock");
    cache
        .entry(root.to_path_buf())
        .or_insert_with(|| {
            let mut names = Names::new();
            for e in walkdir::WalkDir::new(root)
                .into_iter()
                .filter_entry(|e| {
                    let n = e.file_name().to_string_lossy();
                    !matches!(
                        n.as_ref(),
                        "target" | "node_modules" | ".git" | "dist" | ".build"
                    ) && !n.starts_with(".build.")
                        && !(e.depth() > 0
                            && e.file_type().is_dir()
                            && (e.path().join(".git").exists()
                                || e.path().join(".fleet.json").is_file()))
                })
                .flatten()
                .filter(|e| e.file_type().is_file())
            {
                let rel = e
                    .path()
                    .strip_prefix(root)
                    .unwrap_or(e.path())
                    .to_string_lossy()
                    .into_owned();
                names
                    .entry(e.file_name().to_string_lossy().into_owned())
                    .or_default()
                    .push(rel);
            }
            std::sync::Arc::new(names)
        })
        .clone()
}

/// Whether the repository has this decision (a file in docs/decisions, or a backfilled file whose
/// `legacy:` field is the short id) or question (in docs/questions.md).
fn known_id(root: &std::path::Path, id: &str) -> bool {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
    let word = |text: &str| {
        text.match_indices(id).any(|(i, _)| {
            let after = text[i + id.len()..].chars().next();
            !after.is_some_and(|c| c.is_ascii_alphanumeric())
        })
    };
    if id.starts_with("D01") {
        return root.join(format!("docs/decisions/{id}.md")).exists();
    }
    if id.starts_with('D') {
        let legacy = format!("legacy: {id}");
        return std::fs::read_dir(root.join("docs/decisions"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                std::fs::read_to_string(e.path())
                    .unwrap_or_default()
                    .lines()
                    .any(|l| l.trim_end() == legacy)
            });
    }
    word(&read("docs/questions.md"))
}

/// Shortest quote, whitespace squeezed, that can locate evidence: a word or two matches anywhere.
const MIN_QUOTE: usize = 8;

/// Whitespace runs squeezed to one space, ends trimmed.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Why one quote doesn't hold in the checkout, or `None` when it does: the file exists under the
/// root and the text occurs in it verbatim, a run of whitespace counting as one space. `line` says
/// where the text was when the verdict was written; it locates the quote for a reader and isn't
/// checked, so an edit that shifts lines doesn't falsify a verdict, and one that removes the text
/// does.
fn quote_problem(quote: &Value, root: &std::path::Path) -> Option<String> {
    let path = quote["path"].as_str().unwrap_or_default();
    let text = squeeze(quote["text"].as_str().unwrap_or_default());
    if text.chars().count() < MIN_QUOTE {
        return Some(format!(
            "the quote from {path} is shorter than {MIN_QUOTE} characters, too short to locate evidence"
        ));
    }
    let Some(file) = relative_citation(path).map(|p| root.join(p)) else {
        return Some(format!("{path} is not a path inside the repository"));
    };
    let Ok(body) = std::fs::read_to_string(&file) else {
        return Some(format!("{path} is not a readable text file"));
    };
    (!squeeze(&body).contains(&text)).then(|| format!("{path} does not contain the quoted text"))
}

/// Quotes that don't hold in the checkout under `root`, as `criterion: problem` lines.
///
/// A verdict quotes the text it rests on (D01M92BWVDKYNJ0Z8V319RV4E96), so a reader, or
/// `seikika assess check`, can find each quote where it says it is. Matching is verbatim except
/// for whitespace; a quote that is missing, too short or on another line than it says doesn't hold.
pub fn quote_problems(doc: &Value, root: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    for v in doc["verdicts"].as_array().into_iter().flatten() {
        let criterion = v["criterion"].as_str().unwrap_or("?");
        for q in v["quotes"].as_array().into_iter().flatten() {
            if let Some(problem) = quote_problem(q, root) {
                out.push(format!("{criterion}: {problem}"));
            }
        }
    }
    out
}

/// The top-level keys `seikika assess refresh` rewrites without changing a judgment.
const BOOKKEEPING: [&str; 4] = ["subjectHash", "rubricHash", "at", "contributors"];

/// Returns the first 12 lowercase hex digits of the SHA-256 of the serialized judgment.
///
/// Use this value as the subject hash when writing a review of the assessment. It leaves out
/// the version pins, date and contributor list that `assess refresh` rewrites, so re-pinning an assessment
/// whose verdicts still hold keeps its review current (D01M8VWHQNYQF2KWY07D1WS0X6V).
pub fn hash(doc: &Value) -> String {
    let mut judgment = doc.clone();
    if let Some(map) = judgment.as_object_mut() {
        for key in BOOKKEEPING {
            map.remove(key);
        }
    }
    let text = serde_json::to_string(&judgment).unwrap_or_default();
    Sha256::digest(text.as_bytes())
        .iter()
        .take(6)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Builds the stable external ID `assessment:<rubric>/<entity>` from the document.
///
/// An assessment replaces an earlier one with the same rubric and entity. Validate both fields
/// first. A missing or non-string field becomes an empty ID segment.
pub fn external_id(doc: &Value) -> String {
    format!(
        "assessment:{}/{}",
        doc["rubric"].as_str().unwrap_or_default(),
        doc["entity"].as_str().unwrap_or_default()
    )
}

/// Builds catalog record data from a validated assessment document.
///
/// The overall verdict is `fail` if any criterion fails, otherwise `unsure` if any is unsure,
/// otherwise `pass`. The record includes the verdict lists, `hash`, and `path` when supplied.
/// For criteria that failed or were unsure, it identifies missing suggestions and citations.
/// This form recognizes citation shapes without checking the local filesystem. Use [`record_in`]
/// to resolve repository references.
pub fn record(doc: &Value, path: Option<&str>) -> Value {
    record_in(doc, path, None)
}

/// Builds assessment record data and checks local citations against `root` when supplied.
///
/// With a checkout root, the `cited` field lists resolved file paths for review grounding and
/// `unverifiedQuotes` lists the quotes that don't hold ([`quote_problems`]). With `None`, citation
/// checks use the same shape rules as [`record`] and quotes are not read. `unquoted` lists the
/// criteria whose verdict quotes nothing either way.
pub fn record_in(doc: &Value, path: Option<&str>, root: Option<&std::path::Path>) -> Value {
    let by = |v: &str| -> Vec<String> {
        doc["verdicts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["verdict"] == v)
            .filter_map(|c| c["criterion"].as_str().map(str::to_owned))
            .collect()
    };
    let (failing, unsure) = (by("fail"), by("unsure"));
    let verdicts = doc["verdicts"].as_array().cloned().unwrap_or_default();
    let names = |keep: &dyn Fn(&Value) -> bool| -> Vec<String> {
        verdicts
            .iter()
            .filter(|v| keep(v))
            .filter_map(|v| v["criterion"].as_str().map(str::to_owned))
            .collect()
    };
    let unsuggested = names(&|v| {
        v["verdict"] != "pass" && v["suggestion"].as_str().is_none_or(|s| s.trim().is_empty())
    });
    // A verdict that quotes its evidence cites it, path and text; `quotes-hold` checks the quote.
    let uncited = names(&|v| {
        v["quotes"].as_array().is_none_or(Vec::is_empty)
            && !cites(v["reason"].as_str().unwrap_or_default(), root)
    });
    let verdict = if !failing.is_empty() {
        "fail"
    } else if !unsure.is_empty() {
        "unsure"
    } else {
        "pass"
    };
    let mut data = json!({
        "entity": doc["entity"], "rubric": doc["rubric"], "subjectHash": doc["subjectHash"],
        "assessor": doc["assessor"], "at": doc["at"], "verdicts": doc["verdicts"],
        "summary": doc.get("summary").cloned().unwrap_or(Value::Null),
        "verdict": verdict, "failing": failing, "unsure": unsure,
        "unsuggested": unsuggested, "uncited": uncited, "hash": hash(doc),
    });
    if let Some(name) = doc["assessor"]["name"].as_str() {
        let name = name.trim();
        let placeholder = matches!(
            name.to_ascii_lowercase().as_str(),
            "tbd" | "unknown" | "anonymous" | "n/a" | "placeholder"
        );
        data["assessor"]["name"] =
            json!(if !placeholder && name.chars().any(char::is_alphanumeric) {
                name
            } else {
                ""
            });
    }
    data["assessorId"] = json!(crate::calibration::assessor_id(&doc["assessor"]));
    if let Some(p) = path {
        data["path"] = json!(p);
    }
    if let Some(hash) = doc["rubricHash"].as_str() {
        data["rubricHash"] = json!(hash);
    }
    if let Some(contributors) = doc.get("contributors") {
        data["contributors"] = contributors.clone();
    }
    if let Some(root) = root {
        let mut cited: Vec<String> = verdicts
            .iter()
            .flat_map(|v| cited_paths(v["reason"].as_str().unwrap_or_default(), root))
            .collect();
        cited.sort();
        cited.dedup();
        data["cited"] = json!(cited);
        data["unverifiedQuotes"] = json!(quote_problems(doc, root));
    }
    data["unquoted"] = json!(unquoted(doc));
    data
}

/// Case-insensitive names of the primary assessor and their declared contributors.
pub fn participants(primary: Option<&str>, contributors: Option<&Value>) -> BTreeSet<String> {
    let Some(primary) = primary.map(str::trim).filter(|name| !name.is_empty()) else {
        return BTreeSet::new();
    };
    let contributors = contributors
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty());
    std::iter::once(primary)
        .chain(contributors)
        .map(str::to_lowercase)
        .collect()
}

/// Adds review grounding and independent review verdicts to assessment records in place.
///
/// Pass pairs of external ID and [`record_in`] data from the same checkout. A review's `groundedIn`
/// lists citations it shares with its subject or the path of the subject itself. An assessment's
/// `independentReview` holds the verdict of a grounded review with a matching subject hash and a
/// disjoint set of named assessors and contributors. An empty string means no qualifying review
/// was found.
pub fn link_reviews(records: &mut [(String, Value)]) {
    let names = |d: &Value| participants(d["assessor"]["name"].as_str(), d.get("contributors"));
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    };
    // What each assessment cites, plus its own file: a review grounded in its subject cites one.
    let sources: std::collections::HashMap<String, Vec<String>> = records
        .iter()
        .map(|(id, d)| {
            let mut s = strings(&d["cited"]);
            s.extend(d["path"].as_str().map(str::to_owned));
            (id.clone(), s)
        })
        .collect();
    for (_, d) in records.iter_mut() {
        let subject = d["entity"].as_str().unwrap_or_default();
        if let Some(own) = sources.get(subject) {
            let grounded: Vec<String> = strings(&d["cited"])
                .into_iter()
                .filter(|c| own.contains(c))
                .collect();
            d["groundedIn"] = json!(grounded);
        }
    }
    struct Review {
        subject: String,
        hash: String,
        authors: BTreeSet<String>,
        verdict: String,
        eligible: bool,
    }
    let reviews: Vec<_> = records
        .iter()
        .filter(|(_, d)| d["rubric"] == "assessment-quality")
        .map(|(_, d)| Review {
            subject: d["entity"].as_str().unwrap_or_default().to_owned(),
            hash: d["subjectHash"].as_str().unwrap_or_default().to_owned(),
            authors: names(d),
            verdict: d["verdict"].as_str().unwrap_or_default().to_owned(),
            eligible: d["rubricCurrent"] == true
                && d["uncited"].as_array().is_some_and(Vec::is_empty)
                && d["verdicts"]
                    .as_array()
                    .is_some_and(|rows| !rows.is_empty())
                && d["groundedIn"].as_array().is_some_and(|g| !g.is_empty()),
        })
        .collect();
    for (id, d) in records.iter_mut() {
        let hash = d["hash"].as_str().unwrap_or_default();
        let own = names(d);
        let mut candidates = reviews.iter().filter(|r| &r.subject == id);
        let conflict = candidates.clone().any(|r| !r.authors.is_disjoint(&own));
        let verdict = candidates
            .find(|r| {
                r.hash == hash
                    && !own.is_empty()
                    && !r.authors.is_empty()
                    && r.authors.is_disjoint(&own)
                    && r.eligible
            })
            .map(|r| r.verdict.as_str())
            .unwrap_or_default();
        d["reviewAuthorConflict"] = json!(conflict);
        d["independentReview"] = json!(verdict);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_assessment_of_an_older_rubric_is_stale_not_invalid() {
        let m: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1", "portal": {"name": "p", "owner": "group:p", "seikika": "1"}, "kinds": [],
            "rubrics": [{"name": "r", "kind": "Thing", "criteria": [
                {"name": "kept", "question": "Kept?"}, {"name": "added", "question": "Added?"}]}]
        }))
        .expect("manifest");
        let doc = |hash: Value| {
            json!({"rubric": "r", "rubricHash": hash,
            "verdicts": [{"criterion": "kept"}, {"criterion": "dropped"}]})
        };
        assert!(rubric_problems(&m, &doc(json!("an-older-rubric"))).is_empty());
        let twice = json!({"rubric": "r", "rubricHash": "an-older-rubric",
            "verdicts": [{"criterion": "kept"}, {"criterion": "kept"}]});
        assert_eq!(
            rubric_problems(&m, &twice),
            ["duplicate verdict for criterion kept"]
        );
        let current = rubric_hash(&m.rubrics[0]);
        let problems = rubric_problems(&m, &doc(json!(current)));
        assert!(problems.contains(&"dropped is not a criterion of r".to_owned()));
        assert!(problems.contains(&"no verdict for criterion added".to_owned()));
        assert_eq!(rubric_problems(&m, &doc(Value::Null)).len(), 2);
    }

    #[test]
    fn a_review_fingerprint_ignores_re_pinning_but_not_judgment() {
        let doc = json!({"entity": "crate:demo", "rubric": "crate-design",
            "subjectHash": "aaaaaaaaaaaa", "rubricHash": "r1", "at": "2026-11-01",
            "contributors": ["first"], "assessor": {"kind": "agent", "name": "first"},
            "verdicts": [{"criterion": "useful", "verdict": "pass", "reason": "src/lib.rs"}]});
        let mut repinned = doc.clone();
        repinned["subjectHash"] = json!("bbbbbbbbbbbb");
        repinned["rubricHash"] = json!("r2");
        repinned["at"] = json!("2026-12-02");
        repinned["contributors"] = json!(["first", "claude-code"]);
        assert_eq!(hash(&doc), hash(&repinned));
        let mut rejudged = doc.clone();
        rejudged["verdicts"][0]["verdict"] = json!("fail");
        assert_ne!(hash(&doc), hash(&rejudged));
        let mut reassigned = doc.clone();
        reassigned["assessor"]["name"] = json!("second");
        assert_ne!(hash(&doc), hash(&reassigned));
    }

    #[test]
    fn a_nested_repository_does_not_make_a_name_ambiguous() {
        let root = std::env::temp_dir().join(format!("seikika-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("examples/checkout/.git")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("AGENTS.md"), "").unwrap();
        std::fs::write(root.join("examples/checkout/AGENTS.md"), "").unwrap();
        std::fs::create_dir_all(root.join("examples/fleet/acme/web")).unwrap();
        std::fs::write(root.join("examples/fleet/acme/web/.fleet.json"), "{}").unwrap();
        std::fs::write(root.join("examples/fleet/acme/web/AGENTS.md"), "").unwrap();
        std::fs::write(root.join("docs/AGENTS.md"), "").unwrap();
        std::fs::create_dir_all(root.join("one")).unwrap();
        std::fs::write(root.join("one/guide.md"), "").unwrap();
        let names = file_names(&root);
        // Two files of this repository share the name; the nested checkout's and the mirrored
        // project's copies are not counted.
        assert_eq!(names["AGENTS.md"].len(), 2);
        assert_eq!(
            cited_paths("see guide.md", &root),
            vec!["one/guide.md".to_string()]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn verdict_rolls_up() {
        let doc = json!({"entity": "rule:p/c/r", "rubric": "rule-quality", "verdicts": [
            {"criterion": "a", "verdict": "pass"}, {"criterion": "b", "verdict": "unsure"}]});
        let r = record(&doc, Some("assessments/x.yaml"));
        assert_eq!(r["verdict"], "unsure");
        assert_eq!(r["unsure"], json!(["b"]));
        assert_eq!(external_id(&doc), "assessment:rule-quality/rule:p/c/r");
        let failed = json!({"verdicts": [{"criterion": "b", "verdict": "unsure"},
                                         {"criterion": "a", "verdict": "fail"}]});
        assert_eq!(record(&failed, None)["verdict"], "fail");
        assert_eq!(record(&failed, None)["unsuggested"], json!(["b", "a"]));
    }

    #[test]
    fn citations_are_checkable_references() {
        for yes in [
            "see docs/plan.md",
            "per D71",
            "crates/seikika-api/tests",
            "lazy.rs",
            "Q10",
        ] {
            assert!(cites(yes, None), "{yes}");
        }
        for no in [
            "it seems fine",
            "good and/or bad",
            "in 2026",
            "20% failed",
            "yes/no",
        ] {
            assert!(!cites(no, None), "{no}");
        }
    }

    #[test]
    fn a_quote_holds_while_its_text_is_in_the_file() {
        let root = std::env::temp_dir().join(format!("seikika-quotes-{}", std::process::id()));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/plan.md"),
            "# Plan\n\nEvery verdict quotes\n   the text it rests on.\nNothing else.\n",
        )
        .unwrap();
        let doc =
            |quotes: Value| json!({"verdicts": [{"criterion": "grounded", "quotes": quotes}]});
        let holds = [
            json!({"path": "docs/plan.md", "text": "Every verdict quotes the text it rests on."}),
            json!({"path": "docs/plan.md", "line": 4, "text": "quotes the text it rests"}),
            // Lines shift with unrelated edits; the line locates, the text verifies.
            json!({"path": "./docs/plan.md", "line": 9, "text": "Every verdict quotes"}),
        ];
        for q in holds {
            assert!(
                quote_problems(&doc(json!([q.clone()])), &root).is_empty(),
                "{q}"
            );
        }
        let fails = [
            (
                json!({"path": "docs/plan.md", "text": "Every verdict cites"}),
                "does not contain",
            ),
            (
                json!({"path": "docs/gone.md", "text": "Every verdict quotes"}),
                "not a readable",
            ),
            (
                json!({"path": "../plan.md", "text": "Every verdict quotes"}),
                "not a path inside",
            ),
            (
                json!({"path": "/etc/hostname", "text": "Every verdict quotes"}),
                "not a path inside",
            ),
            (
                json!({"path": "docs/plan.md", "text": " Plan "}),
                "too short",
            ),
        ];
        for (q, why) in fails {
            let found = quote_problems(&doc(json!([q.clone()])), &root);
            assert!(
                found.len() == 1 && found[0].starts_with("grounded: ") && found[0].contains(why),
                "{q}: {found:?}"
            );
        }
        let r = record_in(&doc(json!([])), None, Some(&root));
        assert_eq!(r["unquoted"], json!(["grounded"]));
        assert_eq!(r["unverifiedQuotes"], json!([]));
        assert!(
            record(&doc(json!([])), None)
                .get("unverifiedQuotes")
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    fn revisioned_rubric(text: &str) -> Rubric {
        serde_json::from_str(text).unwrap()
    }

    const REVISIONED: &str = r#"{"name": "r", "kind": "Thing", "criteria": [
        {"name": "clear", "question": "Is it clear?", "revision": 1},
        {"name": "pointed", "replaces": ["sharp"], "question": "Is it sharp?", "revision": 2}]}"#;

    #[test]
    fn a_revisioned_rubric_makes_only_changed_meaning_due() {
        let r = revisioned_rubric(REVISIONED);
        assert!(revisioned(&r));
        let doc = |rows: Value| json!({"rubric": "r", "verdicts": rows});
        // An old name answers its successor, and a verdict without a revision answered the first.
        let answered = doc(json!([
            {"criterion": "clear", "verdict": "pass"},
            {"criterion": "sharp", "verdict": "fail", "revision": 2}
        ]));
        assert!(due_criteria(&r, &answered).is_empty());
        let m: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1", "portal": {"name": "p", "owner": "group:p", "seikika": "1"},
            "kinds": [], "rubrics": [serde_json::to_value(&r).unwrap()]
        }))
        .expect("manifest");
        assert!(rubric_problems(&m, &answered).is_empty());
        assert_eq!(
            canonical(&r, &answered)["verdicts"][1]["criterion"],
            "pointed"
        );

        let older = doc(json!([
            {"criterion": "clear", "verdict": "pass"},
            {"criterion": "sharp", "verdict": "fail"},
            {"criterion": "retired", "verdict": "pass"}
        ]));
        assert_eq!(due_criteria(&r, &older), ["pointed"]);
        let missing = doc(json!([{"criterion": "clear", "verdict": "pass"}]));
        assert_eq!(due_criteria(&r, &missing), ["pointed"]);

        assert!(
            rubric_problems(&m, &older).is_empty(),
            "retired and due are not errors"
        );
        let both = doc(json!([
            {"criterion": "pointed", "verdict": "pass", "revision": 2},
            {"criterion": "sharp", "verdict": "pass", "revision": 2}
        ]));
        assert_eq!(
            rubric_problems(&m, &both),
            ["pointed has verdicts under pointed and sharp; keep the one under pointed"]
        );
        let ahead = doc(json!([{"criterion": "clear", "verdict": "pass", "revision": 2}]));
        assert_eq!(
            rubric_problems(&m, &ahead),
            ["clear answers revision 2 of clear, which is at revision 1"]
        );

        let mut quoted = r.clone();
        quoted.require_quotes = true;
        assert_eq!(
            due_criteria(&quoted, &answered),
            ["clear", "pointed"],
            "unquoted verdicts are due"
        );
    }

    #[test]
    fn rewording_or_renaming_a_revisioned_criterion_keeps_its_pins() {
        let r = revisioned_rubric(REVISIONED);
        let reworded =
            revisioned_rubric(&REVISIONED.replace("Is it clear?", "Would a newcomer follow it?"));
        let renamed = revisioned_rubric(&REVISIONED.replace(
            r#""name": "clear","#,
            r#""name": "plain", "replaces": ["clear"],"#,
        ));
        let revised = revisioned_rubric(
            &REVISIONED.replace(r#"clear?", "revision": 1"#, r#"clear?", "revision": 2"#),
        );
        assert_eq!(rubric_hash(&r), rubric_hash(&reworded));
        assert_eq!(rubric_hash(&r), rubric_hash(&renamed));
        assert_ne!(rubric_hash(&r), rubric_hash(&revised));

        let fields = json!({"hash": "abc"}).as_object().unwrap().clone();
        let pin = |r: &Rubric, i: usize| criterion_input(r, &r.criteria[i], "thing:a", &fields);
        assert_eq!(pin(&r, 0), pin(&reworded, 0));
        assert_eq!(pin(&r, 0), pin(&renamed, 0));
        assert_ne!(pin(&r, 0), pin(&revised, 0));

        let plain = revisioned_rubric(
            &REVISIONED
                .replace(r#", "revision": 1"#, "")
                .replace(r#", "revision": 2"#, ""),
        );
        assert!(!revisioned(&plain));
        let plain_reworded = revisioned_rubric(
            &REVISIONED
                .replace(r#", "revision": 1"#, "")
                .replace(r#", "revision": 2"#, "")
                .replace("Is it clear?", "Plain?"),
        );
        assert_ne!(
            rubric_hash(&plain),
            rubric_hash(&plain_reworded),
            "without revisions, any edit is a new version"
        );
    }

    #[test]
    fn with_the_repository_a_citation_must_resolve() {
        let root = std::env::temp_dir().join(format!("seikika-cites-{}", std::process::id()));
        std::fs::create_dir_all(root.join("docs/decisions")).unwrap();
        std::fs::write(root.join("docs/plan.md"), "").unwrap();
        for output in [".build", ".build.staging"] {
            let dir = root.join("examples").join(output);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("plan.md"), "").unwrap();
        }
        std::fs::write(
            root.join("docs/decisions/D01M7VZ2DPS0000000000000000.md"),
            "---\nid: D01M7VZ2DPS0000000000000000\nlegacy: D71\n---\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/questions.md"), "## Q10 a question").unwrap();
        std::fs::write(root.join("README.md"), "").unwrap();
        std::fs::write(root.join("docs/README.md"), "").unwrap();
        let r = Some(root.as_path());
        for yes in [
            "docs/plan.md:12",
            "see plan.md",
            "per D71",
            "open in Q10",
            "https://x.dev",
        ] {
            assert!(cites(yes, r), "{yes}");
        }
        for no in [
            "docs/gone.md",
            "per D7",
            "Q1",
            "good and/or bad",
            "gone.rs",
            "see README.md",
            "a bare https:// prefix",
        ] {
            assert!(!cites(no, r), "{no}");
        }
        assert!(cites("docs/README.md", r), "a path is unambiguous");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_a_current_review_by_someone_else_counts() {
        let a = json!({"entity": "crate:x", "rubric": "crate-design", "subjectHash": "c1",
            "assessor": {"kind": "agent", "name": "ann"}, "verdicts": []});
        let rec = |doc: &Value| (external_id(doc), record_in(doc, None, None));
        let target = rec(&a);
        let hash = target.1["hash"].as_str().unwrap().to_owned();
        let review = |by: &str, h: &str, verdict: &str| {
            json!({"entity": "assessment:crate-design/crate:x", "rubric": "assessment-quality",
                "subjectHash": h, "assessor": {"kind": "agent", "name": by},
                "verdicts": [{"criterion": "c", "verdict": verdict, "reason": "See src/lib.rs."}]})
        };
        let mut target = target;
        target.1["cited"] = json!(["src/lib.rs"]);
        let cases = [
            ("bob", hash.as_str(), json!(["src/lib.rs"]), "fail"),
            ("bob", hash.as_str(), json!(["README.md"]), ""),
            ("ann", hash.as_str(), json!(["src/lib.rs"]), ""),
            (" ann ", hash.as_str(), json!(["src/lib.rs"]), ""),
            ("  ", hash.as_str(), json!(["src/lib.rs"]), ""),
            ("bob", "old", json!(["src/lib.rs"]), ""),
        ];
        for (by, h, cited, want) in cases {
            let mut r = rec(&review(by, h, "fail"));
            r.1["cited"] = cited.clone();
            r.1["rubricCurrent"] = json!(true);
            let mut rs = vec![target.clone(), r];
            link_reviews(&mut rs);
            assert_eq!(rs[0].1["independentReview"], want, "{by} {h} {cited}");
            assert_eq!(rs[1].1["independentReview"], "");
        }
    }

    #[test]
    fn neither_side_of_a_review_can_share_a_contributor() {
        let subject = json!({
            "entity": "crate:x", "rubric": "crate-design",
            "assessor": {"kind": "agent", "name": "ann"},
            "contributors": [" Codex "]
        });
        let target = record(&subject, Some("assessments/x.yaml"));
        let cases = [
            ("codex", json!([]), true),
            ("bob", json!(["Codex"]), true),
            ("bob", json!(["cat"]), false),
        ];
        for (reviewer, contributors, conflict) in cases {
            let doc = json!({
                "entity": external_id(&subject), "rubric": "assessment-quality",
                "subjectHash": target["hash"], "assessor": {"kind": "agent", "name": reviewer},
                "contributors": contributors,
                "verdicts": [{"criterion": "c", "verdict": "pass", "reason": "See assessments/x.yaml."}]
            });
            let mut review = record(&doc, None);
            review["rubricCurrent"] = json!(true);
            review["cited"] = json!(["assessments/x.yaml"]);
            let mut records = [
                (external_id(&subject), target.clone()),
                (external_id(&doc), review),
            ];
            link_reviews(&mut records);
            let linked = &records[0].1;
            assert_eq!(linked["reviewAuthorConflict"], conflict);
            assert_eq!(
                linked["independentReview"],
                if conflict { "" } else { "pass" }
            );
        }
    }
    #[test]
    fn a_quoted_verdict_is_cited_even_when_its_reason_names_no_file() {
        let doc = json!({
            "entity": "thing:a", "rubric": "r", "subjectHash": "h", "at": "2026-12-05",
            "assessor": {"kind": "agent", "name": "a"},
            "verdicts": [
                {"criterion": "quoted", "verdict": "pass", "reason": "It says so.",
                 "quotes": [{"path": "README.md", "line": 1, "text": "It says so"}]},
                {"criterion": "bare", "verdict": "pass", "reason": "It says so."},
                {"criterion": "named", "verdict": "pass", "reason": "README.md says so."}
            ]
        });
        assert_eq!(record_in(&doc, None, None)["uncited"], json!(["bare"]));
    }
}
