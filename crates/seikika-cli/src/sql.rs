//! Local read-only federation. Only explicit command options grant source access.
//! A capture stores the observed input rows so replay never contacts a provider.

mod backend;
mod checks;
#[cfg(feature = "datafusion-engine")]
mod engine;
mod external;
mod grammar;
mod live;
mod metrics;
#[cfg(feature = "datafusion-engine")]
mod planner;
mod process;
mod session;
mod sources;
mod sqlite;
#[cfg(all(test, feature = "portal"))]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Tables = BTreeMap<String, Vec<Vec<Value>>>;

mod options;
pub(super) use options::Options;

#[derive(Serialize, Deserialize, Default)]
struct Snapshot {
    tables: Tables,
    #[serde(skip)]
    #[cfg(feature = "datafusion-engine")]
    paths: engine::Paths,
    #[serde(skip)]
    checkout: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    schemas: external::Schemas,
    observations: BTreeMap<String, Value>,
    started: u64,
    finished: u64,
}

impl Snapshot {
    fn observation_metadata(&self) -> BTreeMap<&str, Value> {
        self.observations
            .iter()
            .map(|(resource, observation)| {
                let mut metadata = observation.clone();
                if let Some(entry) = metadata.as_object_mut() {
                    entry.remove("data");
                }
                (resource.as_str(), metadata)
            })
            .collect()
    }

    // Child policies can mask a field or a field inside an extension namespace.
    // Check the input before trusting a decision, even if SQL filtered out the
    // marker or supplied a default. Ordinary lists keep the visible projection.
    fn restricted_entities(&self) -> bool {
        let Some(rows) = self.tables.get("federation.entities") else {
            return false;
        };
        rows.iter().any(|row| {
            let Some(fields) = row.get(4).and_then(Value::as_object) else {
                return true;
            };
            fields.values().any(|field| {
                field["redacted"] == true
                    || field.as_object().is_some_and(|namespace| {
                        namespace.values().any(|child| child["redacted"] == true)
                    })
            })
        })
    }

    // A level or failing-rule object can be hidden by the child policy.
    // Never treat the absence of readable failures as a positive decision.
    fn incomplete(&self) -> bool {
        self.observations.values().any(|v| v["error"].is_string())
            || self
                .tables
                .get("federation.assessments")
                .is_some_and(|rows| {
                    rows.iter().any(|r| {
                        r.get(4).is_none_or(|level| !level.is_string())
                            || r.get(5).is_none_or(|f| f["redacted"] == true)
                    })
                })
            || self.tables.get("federation.levels").is_some_and(|rows| {
                rows.iter().any(|r| {
                    r.get(3).is_some_and(|l| l == "hidden")
                        && r.get(4).and_then(Value::as_u64) != Some(0)
                })
            })
    }
}

#[derive(Serialize, Deserialize)]
struct Capture {
    version: u32,
    query: String,
    standard: Option<String>,
    snapshot: Snapshot,
    result_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    migrated_from: Option<String>,
    results: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    checks: Option<checks::Checks>,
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

const CAPTURE_LIMIT: u64 = 64 * 1024 * 1024;

fn bounded_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(format!("expected regular file up to {limit} bytes").into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("file too large".into());
    }
    Ok(bytes)
}

fn save(path: &Path, capture: &Capture) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    #[derive(Serialize)]
    struct Envelope<'a> {
        sha256: String,
        capture: &'a Capture,
    }
    serde_json::to_writer(
        &mut file,
        &Envelope {
            sha256: hash(capture)?,
            capture,
        },
    )?;
    if file.as_file().metadata()?.len() > CAPTURE_LIMIT {
        return Err("capture exceeds 64 MiB".into());
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

fn load(path: &Path) -> Result<Capture> {
    let mut data: Value = serde_json::from_slice(&bounded_file(path, CAPTURE_LIMIT)?)?;
    let capture: Capture = serde_json::from_value(data["capture"].take())?;
    if !matches!((capture.version, &capture.checks), (1, None) | (2, Some(_)))
        || data["sha256"] != hash(&capture)?
        || hash(&capture.results)? != capture.result_hash
    {
        return Err("unsupported or damaged SQL capture".into());
    }
    if let Some(checks) = &capture.checks {
        checks.queries()?;
        if capture.standard.is_some()
            || capture
                .results
                .iter()
                .any(|row| row["standard"] != checks.name())
        {
            return Err("checks capture has inconsistent standard identifiers".into());
        }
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
    #[cfg(not(feature = "portal"))]
    return Err("local previews require the standard CLI".into());
    #[cfg(feature = "portal")]
    local_preview(o, action, subject)
}
#[cfg(feature = "portal")]
fn local_preview(o: &Options, action: &str, subject: &str) -> Result<ExitCode> {
    use clap::Parser;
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
    let enabled = options.metrics;
    let mut event = metrics::Event::new(&options);
    let result = execute(options, &mut event);
    if enabled {
        event.emit(&result);
    }
    result.unwrap_or_else(crate::fail)
}

fn inputs(
    o: &mut Options,
    checks: &mut Option<checks::Checks>,
) -> Result<(Snapshot, Option<String>, Option<String>)> {
    if let Some(path) = &o.migrate {
        let c = load(path)?;
        if c.checks.is_some() {
            return Err("use --from to revise a checks file".into());
        }
        let digest = hash(&c)?;
        o.standard = c.standard;
        return Ok((c.snapshot, Some(c.result_hash), Some(digest)));
    }
    if let Some(path) = &o.replay {
        let c = load(path)?;
        *checks = c.checks;
        o.query = Some(c.query);
        o.standard = c.standard;
        return Ok((c.snapshot, Some(c.result_hash), None));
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
        // V2 records the scope and rules together. The legacy flag is absent.
        let standard = c
            .checks
            .as_ref()
            .map(checks::Checks::name)
            .or(c.standard.as_deref());
        let results = c
            .results
            .into_iter()
            .map(|row| vec![json!(standard), row])
            .collect();
        snapshot.tables.insert("evidence.results".into(), results);
        return Ok((snapshot, None, None));
    }
    Ok((
        Snapshot {
            started: now(),
            ..Default::default()
        },
        None,
        None,
    ))
}

fn decide(
    o: &Options,
    spec: Option<&checks::Checks>,
    snapshot: &Snapshot,
    results: &mut Vec<Vec<Value>>,
    expected: Option<String>,
) -> Result<checks::Verdict> {
    let decision = spec.is_some() || o.standard.is_some() || o.preview_action.is_some();
    let incomplete = snapshot.incomplete() || (decision && snapshot.restricted_entities());
    let verdict = if let Some(spec) = spec {
        spec.decide(std::mem::take(results), incomplete)?
    } else {
        let mut rows = if o.batch.is_some() {
            vec![]
        } else {
            results.pop().ok_or("missing query result")?
        };
        let ok = match &o.standard {
            Some(name) => assess(&mut rows, name, incomplete)?,
            None => !incomplete,
        };
        checks::Verdict {
            rows,
            ok,
            incomplete,
        }
    };
    if let Some(expected) = expected
        && expected != hash(&verdict.rows)?
    {
        return Err("replay differed from captured result".into());
    }
    Ok(verdict)
}

fn print_tables(sources: external::Sources) -> ExitCode {
    let mut schema = backend::schema();
    for (name, source) in sources {
        schema[name] = json!(source.columns.keys().collect::<Vec<_>>());
    }
    println!("{schema}");
    ExitCode::SUCCESS
}

fn execute(o: Options, event: &mut metrics::Event) -> Result<ExitCode> {
    if o.engines {
        println!(
            "{}",
            json!({"sqlite":true,"datafusion":cfg!(feature="datafusion-engine"),"process_protocol":1,"portal":cfg!(feature="portal")})
        );
        return Ok(ExitCode::SUCCESS);
    }
    o.check_engine()?;
    #[cfg(not(feature = "portal"))]
    if o.portal.is_some() {
        return Err("--portal requires the standard CLI".into());
    }
    let sources = external::load(&o.source)?;
    if o.tables {
        return Ok(print_tables(sources));
    }
    query(o, sources, event)
}

fn query(
    mut o: Options,
    sources: external::Sources,
    event: &mut metrics::Event,
) -> Result<ExitCode> {
    let offline = o.replay.is_some() || o.from.is_some() || o.migrate.is_some();
    let mut checks = o.checks.as_deref().map(checks::Checks::load).transpose()?;
    let (mut snapshot, expected, migrated_from) = inputs(&mut o, &mut checks)?;
    let mut reads = live::Reads::new(&o, offline)?;
    reads.deadline = event.start + std::time::Duration::from_secs(o.timeout);
    event.reads = Some(reads.clone());
    let Some(session::Evaluation { mut results, plans }) = session::evaluate(
        checks.as_ref(),
        &o,
        &sources,
        &mut snapshot,
        &mut reads,
        event,
    )?
    else {
        return Ok(ExitCode::SUCCESS);
    };
    event.stage("result");
    let checks::Verdict {
        mut rows,
        ok,
        incomplete,
    } = decide(&o, checks.as_ref(), &snapshot, &mut results, expected)?;
    if checks.is_some() {
        event.output_rows = rows.len();
    }
    if o.metrics && (checks.is_some() || o.standard.is_some()) {
        event.decisions(&rows, incomplete, offline);
    }
    if let Some(action) = &o.preview_action {
        if incomplete {
            return Err("incomplete evidence cannot select an action target".into());
        }
        return preview(&o, action, &rows, &reads);
    }
    let observations = snapshot.observation_metadata();
    let mut output = json!({"engine":o.engine,"started":snapshot.started,"finished":snapshot.finished,
        "observations":observations,"incomplete":incomplete,"http_reads":reads.count(),
        "offline":offline,"ok":ok});
    if let Some(spec) = &checks {
        output["checks"] = spec.describe(&plans);
    }
    if let Some(path) = &o.capture {
        let capture = Capture {
            version: if checks.is_some() { 2 } else { 1 },
            checks,
            migrated_from,
            query: o.query.unwrap_or_default(),
            standard: o.standard,
            snapshot,
            result_hash: hash(&rows)?,
            results: rows,
        };
        save(path, &capture)?;
        rows = capture.results;
    }
    if o.batch.is_some() {
        output["results"] = Value::Array(results.into_iter().map(Value::Array).collect());
    } else {
        output["rows"] = Value::Array(rows);
    }
    println!("{output}");
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
