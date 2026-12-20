//! Resolve path-oriented obligations from the same expanded portal and snapshot as report.
mod ci;
mod collection;
mod consumer;
mod standards;
use super::shell_arg;
use crate::report;
use seikika_connect::files::{SKIP_DIRS, glob};
use seikika_derive::{Derived, Entity};
use seikika_model::{Manifest, manifest::Scorecard};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
pub(crate) use standards::definitions;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
    process::{Command, ExitCode},
};

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("subject").required(true).args(["path", "entity"])))]
pub(super) struct Options {
    /// A checkout-relative file, including one that does not yet exist. Run once per file.
    #[arg(value_name = "ONE_FILE")]
    path: Option<PathBuf>,
    /// Look up a known catalog subject directly.
    #[arg(long)]
    entity: Option<String>,
    /// Portal directory or manifest used by the consumer.
    #[arg(long, default_value = ".seikika")]
    portal: PathBuf,
    /// Skip the same connectors as the later report.
    #[arg(long, value_delimiter = ',')]
    skip: Vec<String>,
}

fn relative(path: &Path) -> Result<PathBuf, String> {
    let mut rel = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => rel.push(p),
            Component::CurDir => (),
            _ => return Err("use a checkout-relative file path without '..'".into()),
        }
    }
    if rel.as_os_str().is_empty() || rel.is_dir() {
        return Err("supply a file path".into());
    }
    Ok(rel)
}

/// The connectors whose config selects files by glob, and for each, the config key and the record
/// kind it yields: what a path would become before any connector has run.
const PATH_RECORDS: &[(&str, &[(&str, &str)])] = &[
    (
        "inspection",
        &[
            ("files", "file"),
            ("docs", "doc"),
            ("packages", "package-json"),
        ],
    ),
    (
        "builtin:maintainer",
        &[
            ("docs", "doc-conventions"),
            ("pages", "site-page"),
            ("schemas", "json-schema"),
            ("examples", "example"),
        ],
    ),
];

/// The path selectors of a connector package, if it has any.
fn path_records(
    c: &seikika_model::manifest::Connector,
) -> Option<&'static [(&'static str, &'static str)]> {
    let package = if c.is_local_measurement() {
        "inspection"
    } else {
        c.package.as_str()
    };
    PATH_RECORDS
        .iter()
        .find(|(p, _)| *p == package)
        .map(|(_, records)| *records)
}

fn matches(patterns: &Value, path: &str) -> Result<bool, String> {
    for pattern in patterns.as_array().into_iter().flatten() {
        if glob(pattern.as_str().ok_or("expected a path glob")?)?.is_match(path) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Default)]
struct Rows {
    collections: Vec<Value>,
    scorecards: Vec<Value>,
    campaigns: Vec<Value>,
    rubrics: Vec<Value>,
    seen: BTreeSet<(String, Option<String>)>,
}

struct Lookup<'a> {
    m: &'a Manifest,
    d: &'a Derived,
    advisory: BTreeSet<String>,
    portal: String,
    portal_path: &'a Path,
    skip: String,
}

struct Subject<'a> {
    kind: &'a str,
    id: Option<String>,
    observed: Option<&'a Entity>,
    // A future file may match collection while a custom mapping needs its contents.
    known_fields: Value,
}

impl Lookup<'_> {
    fn subject(&self, rows: &mut Rows, subject: Subject<'_>) {
        let id = subject.id.as_deref();
        if !rows.seen.insert((subject.kind.into(), subject.id.clone())) {
            return;
        }
        let mut cards = std::collections::BTreeMap::new();
        let kind = self.m.kinds.iter().find(|k| k.name == subject.kind);
        for card in self
            .m
            .scorecards
            .iter()
            .filter(|c| kind.is_some_and(|k| c.targets_kind(k)))
        {
            let score = subject
                .observed
                .and_then(|_| id.and_then(|id| self.d.scores.get(&card.name)?.get(id)));
            let state = match score {
                Some(s) if s.level == "skipped" => "outside",
                Some(s)
                    if card.applies_to.is_some()
                        && s.rules.as_ref().is_some_and(|rs| {
                            !rs.is_empty() && rs.values().all(|v| v == "unknown")
                        }) =>
                {
                    let selector = card.applies_to.as_deref().unwrap();
                    if id.and_then(|id| self.d.entity_json(id)).and_then(|facts| {
                        seikika_expr::known::known_value(selector, "entity", &facts)
                    }) == Some(Value::Bool(true))
                    {
                        "applies"
                    } else {
                        "pending"
                    }
                }
                Some(_) => "applies",
                None if id.is_none() => "pending",
                None => match &card.applies_to {
                    None => "applies",
                    Some(expr) => match seikika_expr::known::known_value(
                        expr,
                        "entity",
                        &subject.known_fields,
                    )
                    .and_then(|v| v.as_bool())
                    {
                        Some(true) => "applies",
                        Some(false) => "outside",
                        None => "pending",
                    },
                },
            };
            cards.insert(card.name.as_str(), state);
            rows.scorecards.push(self.card(card, id, state));
        }
        self.campaigns(rows, &subject, &cards);
        self.rubrics(rows, &subject);
    }

    fn campaigns(
        &self,
        rows: &mut Rows,
        subject: &Subject<'_>,
        cards: &std::collections::BTreeMap<&str, &str>,
    ) {
        let id = subject.id.as_deref();
        for c in self.m.campaigns.iter().filter(|c| {
            c.includes
                .iter()
                .any(|i| cards.contains_key(i.scorecard.as_str()))
        }) {
            let progress = self.d.campaigns.get(&c.name);
            let state = match (subject.observed, progress, id) {
                (Some(_), Some(p), Some(id)) if p.entities.contains_key(id) => "applies",
                (Some(_), Some(_), Some(_)) => "outside",
                _ if c
                    .includes
                    .iter()
                    .any(|i| cards.get(i.scorecard.as_str()) == Some(&"outside")) =>
                {
                    "outside"
                }
                _ if c
                    .includes
                    .iter()
                    .filter_map(|i| cards.get(i.scorecard.as_str()))
                    .all(|s| *s == "applies") =>
                {
                    "applies"
                }
                _ => "pending",
            };
            rows.campaigns.push(json!({"name":c.name,"kind":subject.kind,"entity":id,"state":state,
                "status":progress.map(|p|p.status.clone()).unwrap_or_else(||seikika_derive::campaign_status(c, &seikika_derive::utc_ymd_today())),"track":c.track,"targetPercent":c.target_percent(),
                "targets":c.includes,"ci":"goal; blocking requires a configured CI gate"}));
        }
    }

    fn rubrics(&self, rows: &mut Rows, subject: &Subject<'_>) {
        let id = subject.id.as_deref();
        for r in self.m.rubrics.iter().filter(|r| r.kind == subject.kind) {
            let fields = subject.observed.map(|e| &e.fields);
            let state = match fields {
                Some(f) if seikika_api::assess::applies(r, f) => "applies",
                Some(f)
                    if r.scope_field.as_ref().is_some_and(|key| {
                        !seikika_model::extend::get(f, key).is_some_and(Value::is_boolean)
                    }) =>
                {
                    "pending"
                }
                Some(_) => "outside",
                None if r
                    .scope_field
                    .as_ref()
                    .is_some_and(|key| known(&subject.known_fields, key) == Some(false)) =>
                {
                    "outside"
                }
                None if id.is_some()
                    && subject.kind != "Assessment"
                    && r.scope_field
                        .as_ref()
                        .is_none_or(|key| known(&subject.known_fields, key) == Some(true)) =>
                {
                    "applies"
                }
                None => "pending",
            };
            let brief = id.map(|id| {
                format!(
                    "seikika assess brief {} --portal {} --rubric {}{}",
                    shell_arg(id),
                    self.portal,
                    shell_arg(&r.name),
                    self.skip
                )
            });
            rows.rubrics.push(json!({"name":r.name,"kind":r.kind,"entity":id,"state":state,"scopeField":r.scope_field,"next":if state=="pending" {"Save the subject, collect its scope field, and rerun the lookup."}else{"Inspect the criterion evidence before assigning a verdict."},
                "criteria":r.criteria,"sources":r.links,"subjectField":r.subject(),"evidenceInputs":fields.and_then(|f|f.get("writingInputs")).or_else(||subject.known_fields.get("writingInputs")),
                "briefAfterSave":brief,"ci":"editorial judgment; blocking requires a configured gate"}));
        }
    }

    fn card(&self, c: &Scorecard, id: Option<&str>, state: &str) -> Value {
        // A collected draft can already have actionable evidence from its last evaluation.
        let evidence = id
            .and_then(|subject| self.d.scores.get(&c.name)?.get(subject))
            .map(|score| &score.evidence);
        let mut row = json!({"name":c.name,"kind":c.kind,"entity":id,"state":state,"owner":c.owner,"track":c.track,
            "observedEvidence":evidence,
            "selector":c.applies_to,"next":if state=="pending" {"Save the file and rerun preflight to resolve mapping or selector facts."}else{"Review the rule conditions against the intended change."},"rules":c.rules,"ratchet":c.ratchet,"ci":if self.advisory.contains(&c.name) {"advisory"} else {"can block a baseline or change-comparison gate"} });
        if let Some(guidance) = super::publish::index(self.m, c, self.portal_path) {
            row["guidance"] = guidance;
        }
        seikika_api::report::with_scorecard_target(self.m, c, row)
    }
}

fn lookup_path(
    lookup: &Lookup<'_>,
    path: &Path,
    skip: &[String],
    rows: &mut Rows,
) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let existing = path.is_file();
    let ignored = !existing
        && Command::new("git")
            .args(["check-ignore", "-q", "--"])
            .arg(path)
            .output()
            .is_ok_and(|s| s.status.success());
    for c in &lookup.m.connectors {
        let selectors = path_records(c);
        let selects = selectors.is_some();
        let observed_runner = existing && c.package == "builtin:runner";
        if !(selects || observed_runner) || c.runtime != "in-image" || skip.contains(&c.name) {
            continue;
        }
        for scope in collection::path_scopes(c, &cwd, path) {
            let collection::PathScope {
                relative: rel,
                root,
                config: cfg,
                records,
            } = scope;
            observed_subjects(lookup, rows, &c.name, &rel, selects, &records);
            if !selects {
                // Runner records can establish path ownership after collection. Only the
                // connectors in PATH_RECORDS have prospective path selectors.
                continue;
            }
            for &(key, record) in selectors.unwrap_or_default() {
                if !records.iter().any(|r| r == record) || !matches(&cfg[key], &rel)? {
                    continue;
                }
                let excluded = workspace_excludes(&cfg, &rel, ignored)?;
                rows.collections.push(json!({"connector":c.name,"record":record,"state":if excluded {"excluded"} else {"matched"}}));
                if excluded || existing {
                    continue;
                }
                let facts = path_facts(record, &rel, &root, &cfg)?;
                planned_subjects(lookup, rows, &c.name, record, &facts);
            }
        }
    }
    Ok(())
}

fn workspace_excludes(cfg: &Value, rel: &str, git_ignored: bool) -> Result<bool, String> {
    Ok(git_ignored
        || matches(&cfg["exclude"], rel)?
        || rel.split('/').rev().skip(1).any(|d| SKIP_DIRS.contains(&d)))
}

fn observed_subjects(
    lookup: &Lookup<'_>,
    rows: &mut Rows,
    connector: &str,
    rel: &str,
    selects: bool,
    records: &[String],
) {
    // Match actual connector identity, including custom maps and renamed entities.
    for (id, e) in &lookup.d.entities {
        if e.records.iter().any(|(source, record, ext)| {
            source == connector
                && records.contains(record)
                && ((selects && ext == &format!("{record}:{rel}"))
                    || (e.provenance.get("path") == Some(&format!("connector:{connector}"))
                        && e.fields.get("path").and_then(Value::as_str) == Some(rel)))
        }) {
            lookup.subject(
                rows,
                Subject {
                    kind: &e.kind,
                    id: Some(id.clone()),
                    observed: Some(e),
                    known_fields: Value::Null,
                },
            );
        }
    }
}

fn path_facts(record: &str, rel: &str, root: &Path, cfg: &Value) -> Result<Value, String> {
    let mut facts = json!({"path":rel});
    if record == "site-page" {
        let inputs = cfg["pageReview"]
            .as_str()
            .map(|file| seikika_connect::page_review::PageReview::load(root, file))
            .transpose()?
            .and_then(|review| review.inputs(rel));
        // A listed page can still become a draft. Leave that boolean unknown until save.
        if inputs.is_none() {
            facts["writingApplicable"] = json!(false);
        }
        facts["writingInputs"] = json!(inputs.unwrap_or_default());
    }
    Ok(facts)
}

fn planned_subjects(
    lookup: &Lookup<'_>,
    rows: &mut Rows,
    connector: &str,
    record_kind: &str,
    record: &Value,
) {
    for kind in &lookup.m.kinds {
        for map in kind
            .map
            .iter()
            .filter(|m| m.from_parts() == (connector, record_kind))
        {
            let source = map.source_label();
            let id = seikika_expr::known::known_value(&map.id, "record", record)
                .and_then(|v| v.as_str().map(str::to_owned))
                .filter(|_| kind.identity_from.contains(&source));
            let mut fields = seikika_expr::known::known_projection(&map.set, "record", record);
            fields.retain(|name, _| {
                kind.map.len() == 1
                    && kind
                        .sources
                        .fields
                        .get(name)
                        .unwrap_or(&kind.sources.default)
                        .contains(&source)
                    && kind
                        .fields
                        .get(name)
                        .is_some_and(|f| f.authority.is_none() && f.computed.is_none())
            });
            if let Some(id) = &id {
                fields.insert("id".into(), json!(id));
            }
            lookup.subject(
                rows,
                Subject {
                    kind: &kind.name,
                    id,
                    observed: None,
                    known_fields: Value::Object(fields),
                },
            );
        }
    }
}

fn resolve_skip_policy(gates: &[Value], skip: &mut Vec<String>) -> &'static str {
    if !skip.is_empty() {
        return "command line";
    }
    let policies: BTreeSet<_> = gates
        .iter()
        .filter(|g| g["mode"] == "ci" || g["mode"] == "check")
        .filter_map(|g| g["skip"].as_str())
        .collect();
    if policies.len() != 1 {
        return "portal default";
    }
    skip.extend(
        policies
            .into_iter()
            .flat_map(|policy| policy.split(','))
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
    );
    "matching CI report action"
}

pub(super) fn run(mut options: Options) -> Result<ExitCode, String> {
    options
        .portal
        .to_str()
        .ok_or("use a UTF-8 portal path for preflight")?;
    let path = options.path.as_deref().map(relative).transpose()?;
    let gates = ci::gates(&options.portal)?;
    let skip_source = resolve_skip_policy(&gates, &mut options.skip);
    let existing = path.as_ref().is_none_or(|p| p.is_file());
    let (m, d, collected) = if path.is_none() {
        let (_, m, d) = report::live(&options.portal, false, &options.skip)?;
        (m, d, None)
    } else {
        let source = seikika_model::load::load(&options.portal).map_err(|e| e.to_string())?;
        let m = crate::portal::manifest_from(&source)?;
        if let Some(path) = path.as_deref().filter(|path| path.is_file()) {
            let (d, collected) =
                collection::saved_path(&m, &source.root, &options.portal, path, &options.skip)?;
            (m, d, Some(collected))
        } else {
            // A prospective lookup needs policy and declared paths only.
            (m, Derived::default(), None)
        }
    };
    let portal = shell_arg(&options.portal.to_string_lossy());
    let skip = if options.skip.is_empty() {
        String::new()
    } else {
        format!(" --skip {}", shell_arg(&options.skip.join(",")))
    };
    let lookup = Lookup {
        m: &m,
        d: &d,
        advisory: report::advisory(&m),
        portal: portal.clone(),
        portal_path: &options.portal,
        skip: skip.clone(),
    };
    let mut rows = Rows::default();
    let mut standard_source = None;
    let mut resolution = None;
    if let Some(path) = &path {
        standard_source =
            standards::resolve(&lookup, &mut rows, path, &options.portal, &options.skip)?;
        lookup_path(&lookup, path, &options.skip, &mut rows)?;
        resolution = Some(resolution_for(&lookup, &mut rows, &options.portal, path));
    } else if let Some(id) = &options.entity {
        let e = d
            .entities
            .get(id)
            .ok_or_else(|| format!("no entity {id} in the collected portal"))?;
        lookup.subject(
            &mut rows,
            Subject {
                kind: &e.kind,
                id: Some(id.clone()),
                observed: Some(e),
                known_fields: Value::Null,
            },
        );
    }
    let rev = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|r| r.status.success())
        .map(|r| String::from_utf8_lossy(&r.stdout).trim().to_owned());
    let consumer_checks = consumer::checks(m.policies.get("consumerChecks"), path.as_deref())?;
    let result = json!({"path":path,"entity":options.entity,"existing":existing,"portal":options.portal,"sourceRevision":rev,
        "format":"seikika-preflight/v1","manifestDigest":Sha256::digest(serde_json::to_vec(&m).map_err(|e|e.to_string())?).iter().map(|b|format!("{b:02x}")).collect::<String>(), "snapshot":if existing {Some(&d.snapshot)} else {None},"collections":rows.collections,"scorecards":rows.scorecards,"rubrics":rows.rubrics,"campaigns":rows.campaigns,
        "consumerChecks":consumer_checks,"standardSource":standard_source,"resolution":resolution,"ciReportActions":gates,"skipSource":skip_source,"skippedConnectors":options.skip,"commands":[format!("seikika report {portal}{skip}")],
        "collectedConnectors":collected,
        "coverage":"Direct subjects in the selected local portal. CI evidence covers literal GitHub report actions in the checkout; check external or dynamic pipelines separately. Future paths assume collection after save. Other connectors, repository-wide and indirect gates require the full CI report. Re-run after saving or changing policy."});
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    Ok(ExitCode::SUCCESS)
}

/// The path's resolution, with its subjects added to `rows`. Resolution adds to the answer: a
/// path it can't place is reported as `{"error": …}` instead of failing the lookup.
fn resolution_for(lookup: &Lookup<'_>, rows: &mut Rows, portal: &Path, path: &Path) -> Value {
    match resolve_path(lookup.m, portal, path) {
        Ok(r) => {
            resolved_subjects(lookup, rows, &r);
            json!(r)
        }
        Err(e) => json!({ "error": e }),
    }
}

/// What the file is, what owns it and what checks it, from the `languages` section and the
/// checkout alone (D01M9CRSW2S96VQCG91H9CDSGZN). A portal without the section still gets the
/// language and units, and no profile.
fn resolve_path(
    m: &Manifest,
    portal: &Path,
    path: &Path,
) -> Result<seikika_languages::Resolution, String> {
    let cfg = m.languages.clone().unwrap_or_default();
    let (dir, _) = seikika_model::load::resolve(portal).map_err(|e| e.to_string())?;
    let root = seikika_languages::checkout_root(&dir, cfg.root.as_deref());
    let rel = crate::resolve::relative(path, &root)?;
    seikika_languages::Resolver::new(&root, cfg)?.resolve(&rel)
}

/// The subjects resolution reaches: each owning unit's portal entity (via unit), the units
/// themselves and the language, each labelled with how it was reached.
fn resolved_subjects(lookup: &Lookup<'_>, rows: &mut Rows, r: &seikika_languages::Resolution) {
    let mut subjects: Vec<(String, String, String)> = Vec::new();
    let units = lookup.m.languages.as_ref().map(|l| &l.units);
    for u in &r.units {
        let kind = units
            .and_then(|cfg| cfg.attach.get(&u.ecosystem))
            .map(|a| a.kind.clone());
        if let (Some(kind), Some(id)) = (kind, &u.subject) {
            subjects.push((kind, id.clone(), format!("unit {}", u.id)));
        }
        if lookup.m.languages.is_some() {
            subjects.push(("Unit".into(), u.id.clone(), format!("unit {}", u.id)));
        }
    }
    if let (Some(id), Some(_)) = (&r.id, &lookup.m.languages) {
        subjects.push(("Language".into(), id.clone(), "language".into()));
    }
    for (kind, id, via) in subjects {
        let before = rows.scorecards.len();
        lookup.subject(
            rows,
            Subject {
                kind: &kind,
                observed: lookup.d.entities.get(&id),
                id: Some(id.clone()),
                known_fields: Value::Null,
            },
        );
        for row in &mut rows.scorecards[before..] {
            row["via"] = json!(via);
        }
    }
}

/// A boolean the subject is known to have, reading `ns.field` inside its namespace's object.
fn known(fields: &Value, key: &str) -> Option<bool> {
    fields
        .as_object()
        .and_then(|f| seikika_model::extend::get(f, key))
        .and_then(Value::as_bool)
}
