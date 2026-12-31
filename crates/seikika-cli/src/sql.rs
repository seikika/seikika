//! Local read-only federation. Only explicit command options grant source access.
//! A capture stores the observed input rows so replay never contacts a provider.

mod engine;
mod external;
mod live;
mod planner;
mod sources;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Tables = BTreeMap<String, Vec<Vec<Value>>>;

#[derive(clap::Args)]
pub(super) struct Options {
    /// One SELECT or WITH statement. Use --tables for relation names.
    #[arg(required_unless_present_any=["tables","replay"])]
    query: Option<String>,
    /// Print available relations and columns without running source commands.
    #[arg(long, conflicts_with_all=["query","replay"])]
    tables: bool,
    /// Expose a trusted Zero ETL command as byo.NAME via NAME=FILE.json (repeatable).
    #[arg(long, conflicts_with_all=["from","replay"])]
    source: Vec<String>,
    /// Read the local portal's fixtures.
    #[arg(long)]
    portal: Option<PathBuf>,
    /// Run the trusted local portal's connectors instead of using fixtures.
    #[arg(long, requires = "portal")]
    live: bool,
    /// Git checkout whose tracked files to list.
    #[arg(long)]
    workspace: Option<PathBuf>,
    /// GitHub owner/repo to expose (repeatable). Uses GITHUB_TOKEN at api.github.com.
    #[arg(long)]
    github: Vec<String>,
    /// Map Repository ids of the form repository:slug to owner/slug and enable these GitHub keys.
    #[arg(long, requires = "portal")]
    github_org: Option<String>,
    /// Private directory for successful direct provider observations. Requires --ttl.
    #[arg(long,requires="ttl",conflicts_with_all=["replay","from","preview_action"])]
    cache: Option<PathBuf>,
    /// Maximum cached observation age in seconds.
    #[arg(long, requires = "cache")]
    ttl: Option<u64>,
    /// Argo CD application name (repeatable). Set ARGOCD_URL and optionally ARGOCD_TOKEN.
    #[arg(long)]
    argocd: Vec<String>,
    /// Served portal NAME=URL (repeatable). Uses SEIKIKA_SQL_NAME_TOKEN if set.
    #[arg(long)]
    child: Vec<String>,
    /// Dev servers only. Act as this user on loopback child portals.
    #[arg(long, requires = "child")]
    dev_user: Option<String>,
    /// Push a kind restriction down to every child entity list.
    #[arg(long, requires = "child")]
    kind: Option<String>,
    /// Push a CEL filter down to every child entity list.
    #[arg(long, requires = "child")]
    filter: Option<String>,
    /// Scorecard to request from children for federation.assessments and federation.levels.
    #[arg(long, requires = "child")]
    scorecard: Option<String>,
    /// Read a child portal panel as ENTITY=NAME (repeatable).
    #[arg(long, requires = "child")]
    panel: Vec<String>,
    /// Maximum HTTP reads across direct providers and child portals.
    #[arg(long, default_value_t = 50)]
    budget: u32,
    /// Show source dependencies and DataFusion plan without reading any source.
    #[arg(long,conflicts_with_all=["capture","replay","preview_action","tables"])]
    explain: bool,
    /// Evaluate a named standard. Return unique subject and passed (1, 0 or NULL) columns.
    #[arg(long)]
    standard: Option<String>,
    /// Save query, observations and result digest in a new private JSON file.
    #[arg(long, conflicts_with = "tables")]
    capture: Option<PathBuf>,
    /// Rerun a captured query offline and check its result.
    #[arg(long,conflicts_with_all=["query","capture","standard","from","preview_action","portal","child","workspace","github","argocd"])]
    replay: Option<PathBuf>,
    /// Query only the materialized inputs of a previous capture, offline.
    #[arg(long,conflicts_with_all=["portal","child","workspace","github","argocd","preview_action","tables"])]
    from: Option<PathBuf>,
    /// Preview an action for one subject. For a child also select its portal alias.
    #[arg(long,requires="query",conflicts_with_all=["standard","capture"])]
    preview_action: Option<String>,
    /// Action inputs as one JSON object.
    #[arg(long, requires = "preview_action")]
    inputs: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Snapshot {
    tables: Tables,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    schemas: external::Schemas,
    observations: BTreeMap<String, Value>,
    started: u64,
    finished: u64,
}

#[derive(Serialize, Deserialize)]
struct Capture {
    version: u32,
    query: String,
    standard: Option<String>,
    snapshot: Snapshot,
    result_hash: String,
    results: Vec<Value>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn hash(value: &impl Serialize) -> Result<String> {
    use std::fmt::Write;
    let mut hex = String::new();
    for byte in Sha256::digest(serde_json::to_vec(value)?) {
        write!(hex, "{byte:02x}")?;
    }
    Ok(hex)
}

fn save(path: &Path, capture: &Capture) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    serde_json::to_writer(
        &mut file,
        &json!({"sha256":hash(capture)?,"capture":capture}),
    )?;
    file.persist_noclobber(path)?;
    Ok(())
}

fn load(path: &Path) -> Result<Capture> {
    let mut data: Value = serde_json::from_reader(std::fs::File::open(path)?)?;
    let capture: Capture = serde_json::from_value(data["capture"].take())?;
    if capture.version != 1
        || data["sha256"] != hash(&capture)?
        || hash(&capture.results)? != capture.result_hash
    {
        return Err("unsupported or damaged SQL capture".into());
    }
    Ok(capture)
}

fn assess(rows: &mut [Value], name: &str, incomplete: bool) -> Result<bool> {
    let mut subjects = BTreeSet::new();
    let mut ok = !rows.is_empty() && !incomplete;
    for row in rows {
        let subject = row["subject"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("standard needs a nonempty text subject")?;
        if !subjects.insert(subject.to_owned()) {
            return Err("duplicate subject".into());
        }
        // DataFusion JSON extraction yields text, including SQLite-style Boolean digits.
        if let Some(digit @ ("0" | "1")) = row["passed"].as_str() {
            row["passed"] = json!(i64::from(digit == "1"));
        }
        let outcome = match row.get("passed") {
            Some(Value::Null) => "unknown",
            Some(v) if *v == 1 && !incomplete => "pass",
            Some(v) if *v == 0 && !incomplete => "fail",
            Some(v) if *v == 0 || *v == 1 => "unknown",
            _ => return Err("standard needs a passed column containing 1, 0 or NULL".into()),
        };
        row["standard"] = json!(name);
        row["outcome"] = json!(outcome);
        ok &= outcome == "pass";
    }
    Ok(ok)
}

fn preview(o: &Options, action: &str, rows: &[Value], reads: &live::Reads) -> Result<ExitCode> {
    use clap::Parser;
    let [row] = rows else {
        return Err("preview requires one subject".into());
    };
    let subject = row["subject"]
        .as_str()
        .ok_or("select the entity id AS subject")?;
    if !o.child.is_empty() {
        if o.portal.is_some() {
            return Err("choose a local or child action target".into());
        }
        let alias = row["portal"]
            .as_str()
            .ok_or("select a portal alias for a child preview")?;
        let mut matches = o
            .child
            .iter()
            .filter_map(|s| s.split_once('='))
            .filter(|(name, _)| *name == alias);
        let (_, base) = matches.next().ok_or("unknown child alias")?;
        if matches.next().is_some() {
            return Err("ambiguous child alias".into());
        }
        let inputs = serde_json::from_str(o.inputs.as_deref().unwrap_or("{}"))?;
        let result = reads.preview(alias, base, action, subject, &inputs)?;
        println!("{result}");
        return Ok(ExitCode::SUCCESS);
    }
    if o.portal.is_none() {
        return Err("specify --portal or --child for previews".into());
    }
    let mut args =
        crate::Cli::try_parse_from(["seikika", "run", "--preview", "-o", "json", "--", action])?;
    let crate::Command::Run(ref mut options) = args.command else {
        return Err("expected run".into());
    };
    if options.url.is_some() {
        return Err("unset SEIKIKA_URL to preview a local action".into());
    }
    options.entity = Some(subject.to_owned());
    options.portal = o.portal.clone();
    options.fixtures = !o.live;
    options.inputs = o.inputs.clone();
    Ok(crate::run::run(options))
}

pub(super) fn run(options: Options) -> ExitCode {
    execute(options).unwrap_or_else(crate::fail)
}

fn inputs(o: &mut Options) -> Result<(Snapshot, Option<String>)> {
    if let Some(path) = &o.replay {
        let c = load(path)?;
        o.query = Some(c.query);
        o.standard = c.standard;
        return Ok((c.snapshot, Some(c.result_hash)));
    }
    if let Some(path) = &o.from {
        let c = load(path)?;
        let mut snapshot = c.snapshot;
        let observations = snapshot
            .observations
            .iter()
            .map(|(resource, entry)| {
                vec![
                    json!(resource),
                    entry["at"].clone(),
                    json!(entry["cached"] == true),
                    entry["data"].clone(),
                    entry["error"].clone(),
                ]
            })
            .collect();
        snapshot
            .tables
            .insert("evidence.observations".into(), observations);
        let results = c
            .results
            .into_iter()
            .map(|row| vec![json!(c.standard), row])
            .collect();
        snapshot.tables.insert("evidence.results".into(), results);
        return Ok((snapshot, None));
    }
    Ok((
        Snapshot {
            started: now(),
            ..Default::default()
        },
        None,
    ))
}

fn execute(mut o: Options) -> Result<ExitCode> {
    let sources = external::load(&o.source)?;
    if o.tables {
        let mut schema = engine::schema();
        for (name, source) in sources {
            schema[name] = json!(source.columns.keys().collect::<Vec<_>>());
        }
        println!("{schema}");
        return Ok(ExitCode::SUCCESS);
    }
    let offline = o.replay.is_some() || o.from.is_some();
    let (mut snapshot, expected) = inputs(&mut o)?;
    let sql = o.query.as_deref().ok_or("missing query")?;
    let mut db = engine::Database::new()?;
    for (name, source) in &sources {
        snapshot
            .schemas
            .insert(name.clone(), source.columns.clone());
    }
    for (name, columns) in &snapshot.schemas {
        db.register(name, columns)?;
    }
    let plan = db.plan(sql)?;
    if o.explain {
        println!(
            "{}",
            json!({"tables":plan,"http_budget":o.budget,"plan":db.explain()?})
        );
        return Ok(ExitCode::SUCCESS);
    }
    let mut reads = live::Reads::new(&o, offline)?;
    if !offline {
        if plan.iter().any(|name| name.starts_with("evidence.")) {
            return Err("use --from CAPTURE to read materialized results and observations".into());
        }
        sources::collect(&o, &plan, &mut reads, &mut snapshot.tables)?;
        db.rt
            .block_on(external::collect(&sources, &plan, &mut snapshot))?;
    }
    let mut rows = db.evaluate(sql, &plan, &mut snapshot, &reads)?;
    if !offline {
        snapshot.finished = now();
        // Standards decide on frozen evidence. A changing or incomplete replay
        // must not produce a different verdict from the acquisition pass.
        if o.standard.is_some() {
            let frozen = live::Reads::new(&o, true)?;
            let mut evaluator = engine::Database::new()?;
            for (name, columns) in &snapshot.schemas {
                evaluator.register(name, columns)?;
            }
            let replayed = evaluator.evaluate(sql, &plan, &mut snapshot, &frozen)?;
            if replayed != rows {
                return Err("unstable query result. Add a deterministic ORDER BY".into());
            }
            rows = replayed;
        }
    }
    let incomplete = snapshot
        .observations
        .values()
        .any(|v| v["error"].is_string());
    let mut ok = !incomplete;
    if let Some(name) = &o.standard {
        ok = assess(&mut rows, name, incomplete)?;
    }
    let result_hash = hash(&rows)?;
    if expected.is_some_and(|e| e != result_hash) {
        return Err("replay differed from captured result".into());
    }
    if let Some(action) = &o.preview_action {
        if incomplete {
            return Err("incomplete evidence cannot select an action target".into());
        }
        return preview(&o, action, &rows, &reads);
    }
    let observations = snapshot
        .observations
        .iter()
        .map(|(k, v)| {
            let mut metadata = v.clone();
            if let Some(entry) = metadata.as_object_mut() {
                entry.remove("data");
            }
            (k, metadata)
        })
        .collect::<BTreeMap<_, _>>();
    let output = json!({"rows":rows,"started":snapshot.started,"finished":snapshot.finished,
        "observations":observations,"incomplete":incomplete,"http_reads":reads.count(),
        "offline":offline,"ok":ok});
    if let Some(path) = &o.capture {
        save(
            path,
            &Capture {
                version: 1,
                query: sql.to_owned(),
                standard: o.standard,
                snapshot,
                result_hash,
                results: rows,
            },
        )?;
    }
    println!("{output}");
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
