//! `seikika report`: score a repository locally, without a server (docs/design/seikika-for-seikika.md
//! F1, F4; docs/design/ratchets.md). Runs the portal's in-image connectors once (a resync
//! each), recomputes, and prints every scorecard with the evidence for failing rules — as Markdown,
//! JSON, one self-contained HTML page, or a directory for an Astro host.
//!
//! With `--baseline FILE` or `--against REV` it is also a ratchet: `compare` diffs two results
//! documents and `ratchet` is the gate.

use seikika_api::report::rebellion::{LocalDecisions, now as decision_time};
use seikika_api::report::{
    ReportPublications, campaign_defs, component_snapshot, is_peer, number, paydown, title_of,
};
#[cfg(test)]
use seikika_api::report::{public_entity_overviews, unassessed};
use seikika_derive::{Derived, DerivedState, FullRecompute};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

mod baseline_diff;
pub(crate) mod bundle;
mod cache;
mod compare;
mod connector;
pub(crate) mod coverage;
pub(crate) mod evidence;
pub(crate) mod findings;
pub(crate) mod portable;
mod ratchet;
pub(crate) mod tree;
pub(crate) use compare::Change;
use connector::resync;
use ratchet::{Verdict, against, ratchet};

/// Command-line options for producing and checking a local report.
#[derive(clap::Args)]
pub struct Options {
    #[command(flatten)]
    portable: portable::Arguments,
    /// Explain the selected inputs as JSON without starting jobs or writing files.
    #[arg(long, conflicts_with_all=["observations","out","verdict","html","cache","against","baseline","ci","update","accept","fail_on_unknown"])]
    plan_inputs: bool,
    /// Trusted per-source execution and reuse policies for this portal or component tree.
    #[arg(long,value_name="FILE",requires="input_state",conflicts_with_all=["observations","input_replay","fixtures","dataset_plan"])]
    input_plan: Option<PathBuf>,
    /// Delegate selected input tasks to trusted worker commands in this local configuration.
    #[arg(long, value_name = "FILE", requires = "input_plan")]
    input_workers: Option<PathBuf>,
    /// Existing private directory owned by the operator for coordinated local reuse.
    #[arg(long, value_name = "DIR", requires = "input_plan")]
    input_cache: Option<PathBuf>,
    #[command(flatten)]
    reader: bundle::Reader,
    #[command(flatten)]
    export: bundle::Export,
    /// Save a private same-version bundle outside all web roots. Reads assessments and
    /// runs public child report sources even for JSON. Use a new file per attempt.
    #[arg(long,value_name="FILE",requires="input_state",group="input_capture",conflicts_with_all=["input_replay","observations"])]
    capture_inputs: Option<PathBuf>,
    /// Trusted local JSON map of component paths to store adapter commands, epochs and versions.
    /// Read these stores during capture in place of running their portal connectors.
    #[arg(long,value_name="FILE",requires="input_capture",conflicts_with_all=["fixtures","skip","dataset_plan"])]
    input_stores: Option<PathBuf>,
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    pub path: PathBuf,
    /// Evaluate trusted local component portals and compose their offline publication.
    /// Outputs snapshot JSON (default), html or web. --baseline applies to the root only.
    #[arg(long, conflicts_with_all = ["against", "accept", "update", "preview_update", "ci", "verdict", "fail_on_unknown", "all"])]
    pub tree: bool,
    /// Use the portal's fixtures instead of running its connectors.
    #[arg(long)]
    pub fixtures: bool,
    /// Connectors not to run (comma-separated), e.g. a slow runner.
    #[arg(long, value_delimiter = ',')]
    pub skip: Vec<String>,
    /// Print how long each connector and the scoring took, on stderr.
    #[arg(long)]
    pub timings: bool,
    /// Reuse a connector's last result when the checkout is unchanged: the same HEAD tree, diff
    /// and untracked files, connector and PATH. Local loops only; files Git ignores and tool
    /// versions are outside the key. Entries live in SEIKIKA_REPORT_CACHE_DIR, else
    /// $XDG_CACHE_HOME/seikika/report, else ~/.cache/seikika/report.
    #[arg(long, conflicts_with = "fixtures")]
    pub cache: bool,
    /// Output: md (default), json (scores, ratchet results and campaigns), failures (a JSON
    /// list of every failing rule: scorecard, rule, entity, path, the entity's scalar fields,
    /// measure, evidence, fix), standard (STANDARD.md from the manifest alone: no connector
    /// runs and no gate), html (one self-contained page), or web (a directory with that page, its client
    /// bundle, and report.json for the Astro integration). Pass --out DIR for web.
    /// With --baseline or --against and neither -o nor --out, the
    /// verdict is the output, on stdout: a gate says what changed, not every scorecard.
    #[arg(short = 'o', long)]
    pub output: Option<String>,
    /// Write the output to this file instead of stdout.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Also write the one-page HTML report to this file (from the same run).
    #[arg(long)]
    pub html: Option<PathBuf>,
    /// Results file to compare against (the ratchet).
    #[arg(long)]
    pub baseline: Option<PathBuf>,
    /// With --baseline: write the new results when nothing regressed (creates a missing file).
    #[arg(long)]
    pub update: bool,
    /// With --baseline: print a read-only preview of the proposed update on stdout.
    #[arg(long, requires = "baseline", conflicts_with_all = ["update", "ci", "against", "output", "out", "html", "verdict"])]
    pub preview_update: bool,
    /// With --baseline: fail when the results differ from the file in any way.
    #[arg(long)]
    pub ci: bool,
    /// With --baseline: fail (exit 1) when a rule's outcome is unknown although its connector ran
    /// (not excused by --skip), such as a kit whose `optional: true` tool isn't installed. A plain
    /// check passes then, so a gate that must not run without its tools should pass this.
    #[arg(long)]
    pub fail_on_unknown: bool,
    /// With --update: record regressions in these scorecards (comma-separated) instead of
    /// failing, for an intended change to a standard (a tighter threshold, a new pattern).
    /// They are listed; regressions in other scorecards still fail.
    #[arg(long, value_delimiter = ',')]
    pub accept: Vec<String>,
    /// With --accept: keep each campaign's recorded start, so the accepted findings show as the
    /// campaign going backwards (a tool upgrade or a new tool that reports more). Without it,
    /// --accept restarts the campaigns over those scorecards (a changed standard).
    #[arg(long, requires = "accept")]
    pub keep_campaigns: bool,
    /// Write the ratchet's verdict as JSON to this file (result, exit code, regressions,
    /// improvements), for any CI system to read.
    #[arg(long)]
    pub verdict: Option<PathBuf>,
    /// Markdown: list every entity, not only those with a failing or unknown rule.
    #[arg(long)]
    pub all: bool,
    /// Compare with the portal's results at this git commit (e.g. HEAD~1, or a pull request's
    /// base), scored in a temporary worktree, instead of with a baseline file: what this change
    /// made worse or better. Exit 1 on a regression; nothing is written.
    #[arg(long, conflicts_with_all = ["baseline", "update", "ci", "accept"])]
    pub against: Option<String>,
}

pub(crate) const FORMAT: &str = "seikika-report/v1";

pub(crate) struct EvaluationError {
    pub stage: &'static str,
    pub connector: Option<String>,
    pub message: String,
}

impl EvaluationError {
    fn at(stage: &'static str, message: impl std::fmt::Display) -> Self {
        Self {
            stage,
            connector: None,
            message: message.to_string(),
        }
    }
}

/// One connector's resync, or its cached result when `reuse` holds the cache and the checkout key.
fn resync_one(
    c: &seikika_model::manifest::Connector,
    reuse: Option<&(PathBuf, String)>,
    root: &std::path::Path,
    cwd: Option<&std::path::Path>,
) -> Result<Vec<Value>, String> {
    let started = std::time::Instant::now();
    let program = seikika_api::connectors::connector_program(c);
    let config =
        seikika_api::connectors::resolve_config(&c.name, c.config.as_ref().unwrap_or(&Value::Null));
    let run = cache::Run {
        name: &c.name,
        program: &program,
        config: &config,
        kinds: &c.records,
        cwd,
    };
    // The language resolver can read a root or a policy include outside this checkout.
    let key = reuse
        .filter(|_| c.name != seikika_model::reserved::LANGUAGES)
        .map(|(_, state)| cache::key(&run, state));
    if let (Some((dir, _)), Some(key)) = (reuse, &key)
        && let Some(batch) = cache::load(dir, key)
    {
        timing(&format!("connector {}", c.name), started, " (cached)");
        return Ok(batch);
    }
    let read = resync(&c.name, &program, &config, &c.records, cwd);
    let result = read.map(|read| read.rows).map_err(|e| {
        crate::install::missing_connector(root, c, &program)
            .map_or(e, |why| format!("cannot start {why}"))
    });
    if let (Some((dir, _)), Some(key), Ok(batch)) = (reuse, &key, &result) {
        cache::store(dir, key, batch);
    }
    timing(&format!("connector {}", c.name), started, "");
    result
}

/// Inputs from the connectors (in parallel) or the fixtures.
fn inputs(
    fixtures: bool,
    skip: &[String],
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    cwd: Option<&std::path::Path>,
    imported: Option<&BTreeMap<String, Vec<Value>>>,
) -> Result<seikika_store::MemStore, EvaluationError> {
    if fixtures {
        return seikika_store::load_fixtures(root).map_err(|e| EvaluationError::at("fixtures", e));
    }
    let mut store = seikika_store::MemStore::new();
    let mut jobs = Vec::new();
    for c in &m.connectors {
        if skip.contains(&c.name) {
            continue;
        } else if let Some(batch) = imported.and_then(|i| i.get(&c.name)) {
            store.ingest(&c.name, batch);
        } else if c.runtime == "in-image" {
            jobs.push(c);
        } else {
            eprintln!(
                "seikika report: skipping remote connector {} (it pushes to a server)",
                c.name
            );
        }
    }
    collect_connectors(&mut store, &jobs, root, cwd)?;
    Ok(store)
}

/// Add complete snapshots from the selected in-image connectors to a local collection.
pub(crate) fn collect_connectors(
    store: &mut seikika_store::MemStore,
    jobs: &[&seikika_model::manifest::Connector],
    root: &std::path::Path,
    cwd: Option<&std::path::Path>,
) -> Result<(), EvaluationError> {
    if jobs.is_empty() {
        return Ok(());
    }
    let reuse = CACHE
        .load(std::sync::atomic::Ordering::Relaxed)
        .then(|| Some((cache::dir()?, cache::checkout(cwd.unwrap_or(root))?)))
        .flatten();
    let running =
        std::sync::Mutex::new(jobs.iter().map(|c| c.name.clone()).collect::<BTreeSet<_>>());
    let (done, finished) = std::sync::mpsc::channel::<()>();
    let results: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|c| {
                let reuse = reuse.as_ref();
                let running = &running;
                let handle = scope.spawn(move || {
                    let result = resync_one(c, reuse, root, cwd);
                    lock(running).remove(&c.name);
                    result
                });
                (&c.name, handle)
            })
            .collect();
        let running = &running;
        scope.spawn(move || watch_slow_connectors(running, &finished));
        let results = handles
            .into_iter()
            .map(|(name, handle)| {
                (
                    name,
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("connector thread panicked".into())),
                )
            })
            .collect();
        // Dropping the sender wakes the watch at once, so it adds no wait to a fast run.
        drop(done);
        results
    });
    let mut failed = Vec::new();
    for (name, result) in results {
        match result {
            Ok(batch) => {
                store.ingest(name, &batch);
            }
            Err(message) => failed.push((name.as_str(), message)),
        }
    }
    connector_failures(failed)
}

/// One error that names every connector that failed, so that a reader does not meet them one run at
/// a time.
fn connector_failures(failed: Vec<(&str, String)>) -> Result<(), EvaluationError> {
    let names: Vec<_> = failed.iter().map(|(name, _)| *name).collect();
    let skip = names.join(",");
    let mut failed = failed.into_iter();
    let Some((first, mut message)) = failed.next() else {
        return Ok(());
    };
    for (_, why) in failed {
        message.push('\n');
        message.push_str(&why);
    }
    if skip != first {
        message.push_str(&format!("\n--skip {skip} leaves all of these out"));
    }
    Err(EvaluationError {
        stage: "connector",
        connector: Some(first.to_owned()),
        message,
    })
}

/// When a connector is still running after this long, say which and how to leave it out.
const SLOW_CONNECTOR_NOTICE: std::time::Duration = std::time::Duration::from_secs(15);

fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Until `finished` disconnects, name the connectors still in `running` after
/// [`SLOW_CONNECTOR_NOTICE`], then once a minute, so a command that waits on them is not silent
/// (friction #430).
fn watch_slow_connectors(
    running: &std::sync::Mutex<BTreeSet<String>>,
    finished: &std::sync::mpsc::Receiver<()>,
) {
    let start = std::time::Instant::now();
    let mut next = SLOW_CONNECTOR_NOTICE;
    loop {
        match finished.recv_timeout(next.saturating_sub(start.elapsed())) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        }
        let names: Vec<String> = lock(running).iter().cloned().collect();
        if !names.is_empty() {
            eprintln!("{}", slow_connector_notice(&names, next.as_secs()));
        }
        next += std::time::Duration::from_secs(60);
    }
}

fn slow_connector_notice(names: &[String], seconds: u64) -> String {
    let (noun, pronoun) = if names.len() == 1 {
        ("connector", "it")
    } else {
        ("connectors", "them")
    };
    format!(
        "seikika: still running {noun} {} after {seconds} s; --skip {} leaves {pronoun} out",
        names.join(", "),
        names.join(",")
    )
}

/// The ratchet's view of the results: level and failing rules with evidence counts (null when the
/// evidence isn't a list), per scorecard and entity.
fn results(
    m: &seikika_model::Manifest,
    d: &Derived,
    advisory: &BTreeSet<String>,
) -> Result<Value, String> {
    let identity = findings::policy(m);
    let mut cards = Map::new();
    for (card, entities) in d.scores.iter().filter(|(c, _)| !advisory.contains(*c)) {
        let mut rows = Map::new();
        for (id, s) in entities.iter().filter(|(id, _)| !is_peer(d, card, id)) {
            let failing: Map<String, Value> = s
                .rules
                .iter()
                .flatten()
                .filter(|(_, o)| *o == "fail")
                .map(|(r, _)| {
                    // The rule's measure when it has one; otherwise how many evidence items.
                    let n = match s.measures.get(r) {
                        Some(x) => number(*x),
                        None => json!(s.evidence.get(r).and_then(Value::as_array).map(Vec::len)),
                    };
                    (r.clone(), n)
                })
                .collect();
            // Missing data leaves the rule unevaluated. Comparable rows report this
            // separately. A compact floor cannot establish that a new row is clean.
            let unknown: Vec<&String> = s
                .rules
                .iter()
                .flatten()
                .filter(|(_, o)| *o == "unknown")
                .map(|(r, _)| r)
                .collect();
            let mut row = json!({"level": s.level});
            if let Some(rules) = identity.get(card.as_str()) {
                let keys = findings::record(card, id, s, rules)?;
                if !keys.is_empty() {
                    row["findingKeys"] = Value::Object(keys);
                }
            }
            if !failing.is_empty() {
                row["failing"] = Value::Object(failing);
            }
            if !unknown.is_empty() {
                row["unknown"] = json!(unknown);
            }
            let waived: Vec<&String> = s
                .rules
                .iter()
                .flatten()
                .filter(|(_, o)| *o == "waived")
                .map(|(r, _)| r)
                .collect();
            if !waived.is_empty() {
                row["waived"] = json!(waived);
            }
            rows.insert(id.clone(), row);
        }
        cards.insert(card.clone(), Value::Object(rows));
    }
    Ok(Value::Object(cards))
}

/// Per scorecard, entity and failing rule counted by its evidence: each item's key
/// (crate::causes::evidence_key), sorted. The baseline keeps them beside `results`, so a list
/// that grew can say which items are new. Not compared: a key-only difference is never a
/// regression and never makes the baseline stale.
fn evidence_keys(d: &Derived, advisory: &BTreeSet<String>) -> Value {
    let mut cards = Map::new();
    for (card, entities) in d.scores.iter().filter(|(c, _)| !advisory.contains(*c)) {
        let mut rows = Map::new();
        for (id, s) in entities.iter().filter(|(id, _)| !is_peer(d, card, id)) {
            let rules: Map<String, Value> = s
                .rules
                .iter()
                .flatten()
                .filter(|(r, o)| *o == "fail" && !s.measures.contains_key(*r))
                .filter_map(|(r, _)| {
                    let items = s.evidence.get(r)?.as_array().filter(|a| !a.is_empty())?;
                    let mut keys: Vec<String> =
                        items.iter().map(crate::causes::evidence_key).collect();
                    keys.sort();
                    Some((r.clone(), json!(keys)))
                })
                .collect();
            if !rules.is_empty() {
                rows.insert(id.clone(), Value::Object(rules));
            }
        }
        if !rows.is_empty() {
            cards.insert(card.clone(), Value::Object(rows));
        }
    }
    Value::Object(cards)
}

/// Scorecards with `ratchet: {advisory: true}`: reported, never in the baseline or the comparison
/// (judgement-based cards, whose assessments go stale when their subject changes).
pub(crate) fn advisory(m: &seikika_model::Manifest) -> BTreeSet<String> {
    m.scorecards
        .iter()
        .filter(|sc| sc.ratchet.as_ref().and_then(|r| r["advisory"].as_bool()) == Some(true))
        .map(|sc| sc.name.clone())
        .collect()
}

/// Each campaign's starting point, as the baseline records it: kept while the campaign's `start`
/// is unchanged, recorded from this run the first time the campaign is active. Changing `start`
/// restarts the campaign from the current state, and so does `--accept` on a scorecard the
/// campaign includes: an intended change to a standard changes what the campaign pays down. A
/// restarted campaign keeps the start it replaced under `restartedFrom`, so its history isn't lost.
fn campaign_starts(
    m: &seikika_model::Manifest,
    d: &Derived,
    before: Option<&Value>,
    accept: &[String],
) -> Map<String, Value> {
    let mut out = Map::new();
    for c in &m.campaigns {
        let start = json!(c.start);
        let restarted = c.includes.iter().any(|i| accept.contains(&i.scorecard));
        if let Some(was) = before.and_then(|b| b.get(&c.name))
            && was["start"] == start
            && !restarted
        {
            out.insert(c.name.clone(), was.clone());
            continue;
        }
        let Some(p) = d.campaigns.get(&c.name).filter(|p| p.status == "active") else {
            continue;
        };
        let mut rec = json!({
            "start": start,
            "recorded": seikika_derive::utc_ymd_today(),
            "inScope": p.in_scope,
            "short": p.in_scope - p.meeting
        });
        if let Some(x) = p.measure {
            rec["measure"] = number(x);
        }
        if let Some(was) = before.and_then(|b| b.get(&c.name)) {
            let mut from = was.clone();
            if let Some(o) = from.as_object_mut() {
                o.remove("restartedFrom"); // one level of history is enough to read a restart
            }
            rec["restartedFrom"] = from;
        }
        out.insert(c.name.clone(), rec);
    }
    out
}

/// One line per campaign with a recorded start, for the ratchet's summary.
fn paydown_lines(starts: &Map<String, Value>, d: &Derived) -> Vec<String> {
    let part = |label: &str, x: &Value| {
        format!(
            "{label} {} → {} ({}% of the way)",
            x["from"], x["now"], x["percentDone"]
        )
    };
    starts
        .iter()
        .filter_map(|(name, start)| {
            let p = paydown(start, d.campaigns.get(name)?);
            let mut parts = vec![part("entities short", &p["entitiesShort"])];
            if p.get("measure").is_some() {
                parts.push(part("measure", &p["measure"]));
            }
            Some(format!(
                "campaign {name} since {}: {}",
                p["recorded"].as_str().unwrap_or("?"),
                parts.join("; ")
            ))
        })
        .collect()
}

pub(crate) use seikika_model::markdown::{inline_code, md_links};

fn markdown(m: &seikika_model::Manifest, d: &Derived, all: bool) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "# {} — scorecards",
        m.portal.title.as_deref().unwrap_or(&m.portal.name)
    );
    let judged = crate::judged::judged_rules(m);
    if !judged.is_empty() {
        let _ = writeln!(s, "\n{}", crate::judged::LEGEND);
    }
    for sc in &m.scorecards {
        let rows = d.scores.get(&sc.name).cloned().unwrap_or_default();
        let mut tally: BTreeMap<&str, usize> = BTreeMap::new();
        for r in rows.values() {
            *tally.entry(r.level.as_str()).or_default() += 1;
        }
        let counts: Vec<String> = tally.iter().map(|(l, n)| format!("{l}: {n}")).collect();
        // A scorecard with no entities (a tool with no findings, whose kit records only files with
        // findings) says so, instead of printing an empty "()".
        let counts = if counts.is_empty() {
            "no entities".to_owned()
        } else {
            counts.join(", ")
        };
        if let Some(c) = d.comparisons.get(&sc.name) {
            comparison_md(&mut s, sc, c, &rows, d);
            continue;
        }
        let n = judged.iter().filter(|(c, _)| *c == sc.name).count();
        let basis = match n {
            0 => String::new(),
            n if n == sc.rules.len() => {
                format!(" · every rule agent-judged {}", crate::judged::MARK)
            }
            n => format!(
                " · {n} of {} rules agent-judged {}",
                sc.rules.len(),
                crate::judged::MARK
            ),
        };
        let _ = writeln!(s, "\n## {}  ({counts}){basis}\n", sc.name);
        let shown = |r: &&seikika_derive::Score| {
            r.level != "skipped" && (all || r.rules.iter().flatten().any(|(_, o)| o != "pass"))
        };
        let quiet = rows
            .values()
            .filter(|r| r.level != "skipped" && !shown(r))
            .count();
        if quiet > 0 {
            let _ = writeln!(
                s,
                "{quiet} pass every rule (not listed; `--all` lists them).\n"
            );
        }
        let name = |rule: &str| crate::judged::marked(&judged, &sc.name, rule);
        for (id, r) in rows.iter().filter(|(_, r)| shown(r)) {
            entity_md(&mut s, id, r, &name);
        }
    }
    s
}

/// One entity's line in the markdown report: its level, the rules it fails and up to five items
/// of each rule's evidence. `name` is how a rule is named (crate::judged::marked).
fn entity_md(s: &mut String, id: &str, r: &seikika_derive::Score, name: &dyn Fn(&str) -> String) {
    use std::fmt::Write as _;
    let failing: Vec<String> = r
        .rules
        .iter()
        .flatten()
        .filter(|(_, o)| *o != "pass")
        .map(|(n, _)| name(n))
        .collect();
    let _ = writeln!(
        s,
        "- **{}** `{id}`{}",
        r.level,
        if failing.is_empty() {
            String::new()
        } else {
            format!(": {}", failing.join(", "))
        }
    );
    for (rule, ev) in &r.evidence {
        let rule = name(rule);
        let items: Vec<String> = match ev {
            Value::Array(xs) => xs
                .iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect(),
            other => vec![other.to_string()],
        };
        for item in items.iter().take(5) {
            let _ = writeln!(s, "  - {rule}: {}", item.lines().next().unwrap_or(""));
        }
        if items.len() > 5 {
            let _ = writeln!(s, "  - {rule}: … {} more", items.len() - 5);
        }
    }
}

/// A comparative scorecard as one table: a row per rule, a column per entity (outcome and
/// value), and the subject's standing against each peer.
fn comparison_md(
    s: &mut String,
    sc: &seikika_model::manifest::Scorecard,
    c: &seikika_derive::Comparison,
    rows: &BTreeMap<String, seikika_derive::Score>,
    d: &Derived,
) {
    use std::fmt::Write as _;
    let subject = title_of(d, &c.subject);
    let verdicts: Vec<String> = c
        .peers
        .iter()
        .map(|p| format!("{} against {}", c.verdict[p], title_of(d, p)))
        .collect();
    let _ = writeln!(
        s,
        "\n## {}  ({subject}: {}{})\n",
        sc.name,
        verdicts.join("; "),
        if c.verdict_rule == "majority" {
            ", by the majority of rules"
        } else {
            ""
        }
    );
    if let Some(t) = &sc.title {
        let _ = writeln!(s, "{t}\n");
    }
    let ids: Vec<&String> = std::iter::once(&c.subject).chain(&c.peers).collect();
    let mut head = String::from("| Rule |");
    let mut rule_line = String::from("|---|");
    for id in &ids {
        let _ = write!(head, " {} |", title_of(d, id));
        rule_line.push_str("---|");
    }
    for p in &c.peers {
        let _ = write!(head, " vs {} |", title_of(d, p));
        rule_line.push_str("---|");
    }
    let _ = writeln!(s, "{head}\n{rule_line}");
    for r in &sc.rules {
        let mut line = format!("| {} |", r.name);
        for id in &ids {
            let score = rows.get(*id);
            let outcome = score
                .and_then(|x| x.rules.as_ref()?.get(&r.name))
                .map_or("—", String::as_str);
            let cell = match score.and_then(|x| x.values.get(&r.name)) {
                Some(v) => format!(
                    "{outcome}, {}{}",
                    number(*v),
                    r.unit
                        .as_deref()
                        .map(|u| format!(" {u}"))
                        .unwrap_or_default()
                ),
                None => outcome.to_owned(),
            };
            let _ = write!(line, " {cell} |");
        }
        for p in &c.peers {
            let standing = c
                .rules
                .get(&r.name)
                .and_then(|m| m.get(p))
                .map_or("unknown", String::as_str);
            let _ = write!(line, " {standing} |");
        }
        let _ = writeln!(s, "{line}");
    }
}

/// The `include` entries of the portal's own manifest file (packages and their parameters).
fn includes(path: &std::path::Path) -> Vec<Value> {
    let file = if path.is_dir() {
        path.join("seikika.yaml")
    } else {
        path.to_path_buf()
    };
    let doc: Value = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_norway::from_str(&t).ok())
        .unwrap_or(Value::Null);
    doc["include"].as_array().cloned().unwrap_or_default()
}

/// One scorecard's section of STANDARD.md: what it is and its rules. No counts: the file is a
/// function of the manifest, so it can be committed and checked like the baseline.
fn standard_scorecard(
    s: &mut String,
    sc: &seikika_model::manifest::Scorecard,
    judged: &BTreeSet<(String, String)>,
) {
    use std::fmt::Write as _;
    let _ = writeln!(s, "## {}\n", sc.title.as_deref().unwrap_or(&sc.name));
    if let Some(desc) = &sc.description {
        let _ = writeln!(s, "{}\n", desc.trim());
    }
    if let Some(why) = &sc.rationale {
        let _ = writeln!(
            s,
            "**Why:** {}\n",
            why.split_whitespace().collect::<Vec<_>>().join(" ")
        );
    }
    if !sc.links.is_empty() {
        let _ = writeln!(s, "See {}.\n", md_links(&sc.links));
    }
    let _ = writeln!(
        s,
        "Scorecard `{}` over `{}` entities, owned by {}. `seikika report` lists what fails now. \
         *Measured* rules check facts a tool or connector read; *judged* rules pass on an agent's \
         assessment (`seikika assess`).\n",
        sc.name,
        sc.target_label(),
        sc.owner
    );
    if let Some(scope) = &sc.applies_to {
        let _ = writeln!(s, "Applies when {}.\n", inline_code(scope));
    }
    let _ = writeln!(
        s,
        "| Rule | Level | Basis | Passes when | Why | Fix |\n|---|---|---|---|---|---|"
    );
    let cell = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('|', "\\|")
    };
    for r in &sc.rules {
        let basis = if judged.contains(&(sc.name.clone(), r.name.clone())) {
            "judged"
        } else {
            "measured"
        };
        let mut why = cell(r.rationale.as_deref().unwrap_or(""));
        if !r.links.is_empty() {
            let _ = write!(why, " {}", md_links(&r.links));
        }
        let _ = writeln!(
            s,
            "| `{}` | {} | {basis} | `{}` | {} | {} |",
            r.name,
            r.level,
            cell(&r.check),
            why.trim(),
            cell(r.fix.as_deref().unwrap_or(""))
        );
    }
    let _ = writeln!(s);
    crate::authoring::publish::reference_section(s, sc);
}

/// The packages the portal includes, with the parameters it gives them.
fn standard_packages(s: &mut String, incs: &[Value]) {
    use std::fmt::Write as _;
    if incs.is_empty() {
        return;
    }
    let _ = writeln!(s, "## Packages and their settings\n");
    let _ = writeln!(
        s,
        "Change a standard by changing these parameters in the portal's `seikika.yaml`.\n"
    );
    for i in incs {
        let _ = writeln!(s, "- `{}`", i["package"].as_str().unwrap_or("?"));
        for (k, v) in i["with"].as_object().into_iter().flatten() {
            let _ = writeln!(s, "  - `{k}`: {}", inline_code(&v.to_string()));
        }
    }
    let _ = writeln!(s);
}

/// The campaigns; `seikika campaign --portal` shows their progress.
fn standard_campaigns(s: &mut String, m: &seikika_model::Manifest) {
    use std::fmt::Write as _;
    if m.campaigns.is_empty() {
        return;
    }
    let _ = writeln!(s, "## Campaigns\n");
    for c in &m.campaigns {
        let _ = writeln!(
            s,
            "- **{}** (`{}`): {}",
            c.title.as_deref().unwrap_or(&c.name),
            c.name,
            c.description.as_deref().unwrap_or("").trim(),
        );
    }
    let _ = writeln!(s);
}

/// The commands to report, gate, update and change the standard, and a CI workflow.
fn standard_commands(s: &mut String, portal: &str, baseline: &str, accept: &str) {
    use std::fmt::Write as _;
    let rows = [
        (
            "List every failure, with path, fields, measure, evidence and fix (JSON)",
            format!("seikika report {portal} -o failures"),
        ),
        (
            "Gate: exit 1 when anything got worse than the baseline",
            format!("seikika report {portal} --baseline {baseline}"),
        ),
        (
            "What this branch changed, against its base",
            format!("seikika report {portal} --against origin/main"),
        ),
        (
            "Record improvements (commit the file)",
            format!("seikika report {portal} --baseline {baseline} --update"),
        ),
        (
            "Change a standard on purpose (new pattern, lower limit)",
            format!("seikika report {portal} --baseline {baseline} --update --accept {accept}"),
        ),
        (
            "Campaign progress since its start",
            format!("seikika campaign --portal {portal} --baseline {baseline}"),
        ),
        (
            "See exactly what a tool ran, to run it alone",
            format!("seikika connector records --portal {portal} --name <connector>"),
        ),
    ];
    let _ = writeln!(
        s,
        "## Commands\n\nRun from the repository root.\n\n| To | Run |\n|---|---|"
    );
    for (to, run) in rows {
        let _ = writeln!(s, "| {to} | `{run}` |");
    }
    let _ = writeln!(
        s,
        "\n`--baseline` alone fails only on regressions. `--ci` also fails when the baseline is out of \
         date (an improvement not yet recorded), so the committed file always matches the code.\n"
    );
    let _ = writeln!(
        s,
        "## CI\n\n```yaml\n# .github/workflows/seikika.yml\nname: seikika\non:\n  pull_request:\n  push: {{branches: [main]}}\npermissions: {{contents: read}}\njobs:\n  report:\n    runs-on: ubuntu-latest\n    steps:\n      # Pin both to a full commit SHA, with the tag in a comment (zizmor's unpinned-uses).\n      - uses: actions/checkout@<sha> # v6\n        with: {{persist-credentials: false}}\n      # The tools the portal pins must be installed first: `seikika tools install` or your\n      # installer, from the versions under `tools:`; the action runs `seikika doctor`.\n      - uses: seikika/seikika/actions/report@<sha> # <version>\n        with:\n          seikika-version: \"<version>\"\n          portal: {portal}\n          baseline: {baseline}\n          mode: ci    # or check: fail on regressions only\n```"
    );
}

/// `-o standard`: the portal's STANDARD.md, generated from the manifest so it can't drift: each
/// scorecard with its rules and fixes, the packages and their parameters, the campaigns, the
/// commands, and a CI workflow.
fn standard(o: &Options, m: &seikika_model::Manifest) -> String {
    use std::fmt::Write as _;
    let portal = o.path.display().to_string();
    let baseline = o.baseline.as_ref().map_or_else(
        || format!("{portal}/results.json"),
        |b| b.display().to_string(),
    );
    let mut s = String::new();
    let title = m.portal.title.as_deref().unwrap_or(&m.portal.name);
    let _ = writeln!(s, "# {title}: standards\n");
    let _ = writeln!(
        s,
        "Generated by `seikika report {portal} -o standard` from the portal's manifest; regenerate it, \
         don't edit it. Seikika is the box these standards are carried in; the tools that check them \
         run on their own too (each record's `command`).\n"
    );
    let judged = crate::judged::judged_rules(m);
    for sc in &m.scorecards {
        standard_scorecard(&mut s, sc, &judged);
    }
    let incs: Vec<Value> = includes(&o.path)
        .into_iter()
        .filter(|i| i.get("package").is_some())
        .collect();
    standard_packages(&mut s, &incs);
    standard_campaigns(&mut s, m);
    let accept = m
        .scorecards
        .first()
        .map_or("<scorecard>", |sc| sc.name.as_str());
    standard_commands(&mut s, &portal, &baseline, accept);
    s
}

// A portal-only extension build can leave the stock report templates behind.
// When the API supplies no shared bytes, both templates must be full exports.
// Only the lengths of the materialized files are needed at compile time.
const _: () = assert!(
    (!seikika_api::ui::REPORT_BODY.is_empty() && !seikika_api::ui::REPORT_CSS.is_empty())
        || (include_bytes!("../report-dist/embedded.js").len()
            == include_bytes!("../report-dist/seikika-report.js").len()
            && include_bytes!("../report-dist/embedded.html").len()
                == include_bytes!("../report-dist/report.html").len()),
    "Incompatible portal and report builds. Run pnpm build at the workspace root."
);

// The standard build reuses the portal's script and scoped styles. An extension
// build supplies the whole offline client because its imports must work on file://.
fn report_client() -> String {
    include_str!("../report-dist/embedded.js")
        .replace("/*REPORT_BODY*/", seikika_api::ui::REPORT_BODY)
}

/// A self-contained page built from the same Astro integration used by GitHub Pages.
fn html_page(data_json: &str) -> String {
    let embedded = data_json.replace('<', "\\u003c");
    include_str!("../report-dist/embedded.html")
        .replace("/*REPORT_CSS*/", seikika_api::ui::REPORT_CSS)
        .replace("/*CLIENT*/", &report_client())
        .replace("/*DATA*/", &embedded)
}

/// The self-contained page, opened on `route` (such as `#entity/crate:x`) unless the address
/// already names one.
pub(crate) fn html_page_at(data_json: &str, route: &str) -> String {
    let route = serde_json::to_string(route)
        .unwrap_or_default()
        .replace('<', "\\u003c");
    html_page(data_json).replacen(
        "<head>",
        &format!("<head><script>if(!location.hash)location.hash={route}</script>"),
        1,
    )
}

/// One-file `index.html`, its client bundle, and `report.json` for an Astro host.
pub(crate) fn write_web_parts(dir: &std::path::Path, data_json: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let write = |name: &str, body: &str| {
        let path = dir.join(name);
        std::fs::write(&path, body).map_err(|e| format!("{}: {e}", path.display()))
    };
    write("seikika-report.js", &report_client())?;
    write("report.json", data_json)?;
    write("index.html", &html_page(data_json))?;
    Ok(())
}

/// `seikika connector records`: one resync of a portal's connector, its records printed as NDJSON.
/// What a tool reported, before any rule reads it; lint records carry the `command` that
/// reproduces them with the tool alone. `strict` fails when the connector logs an error.
pub fn connector_records(portal: &std::path::Path, name: &str, strict: bool) -> ExitCode {
    let run = || -> Result<connector::Read, String> {
        let src = seikika_model::load::load(portal).map_err(|e| e.to_string())?;
        let m = crate::portal::manifest_from(&src)?;
        let c = m
            .connectors
            .iter()
            .find(|c| c.name == name)
            .ok_or(format!("no connector {name} in {}", portal.display()))?;
        let program = seikika_api::connectors::connector_program(c);
        let config = seikika_api::connectors::resolve_config(
            &c.name,
            c.config.as_ref().unwrap_or(&Value::Null),
        );
        resync(&c.name, &program, &config, &c.records, None)
    };
    match run() {
        Ok(read) => {
            for r in read.rows {
                println!("{r}");
            }
            if strict && read.errors > 0 {
                eprintln!("error: the connector {name} logged an error, see above");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// `seikika campaign --portal`: campaign progress from one local run, without a server; with a
/// baseline, the paydown since its recorded start.
pub fn campaign_local(
    portal: &std::path::Path,
    name: Option<&str>,
    baseline: Option<&std::path::Path>,
    skip: &[String],
    output: &str,
) -> ExitCode {
    let (_, m, d) = match live(portal, false, skip) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let recorded = baseline
        .and_then(|b| std::fs::read_to_string(b).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|b| b["campaigns"].clone());
    let starts = campaign_starts(&m, &d, recorded.as_ref(), &[]);
    let mut defs = campaign_defs(&m, &d, &starts);
    if let Some(n) = name {
        defs.retain(|k, _| k == n);
        if defs.is_empty() {
            eprintln!("error: no campaign {n}");
            return ExitCode::from(2);
        }
    }
    if output == "json" {
        println!("{}", seikika_derive::pyjson::pretty(&Value::Object(defs)));
        return ExitCode::SUCCESS;
    }
    for (n, c) in &defs {
        campaign_lines(n, c);
    }
    ExitCode::SUCCESS
}

/// One campaign's progress as text: who meets it, and its paydown since the recorded start, in
/// entities and in its measure, as an absolute count and as a share of the way to zero.
fn campaign_lines(n: &str, c: &Value) {
    let title = c["title"].as_str().unwrap_or(n);
    if c["inScope"].as_u64() == Some(0) {
        println!("{title} ({n}): nothing in scope (no entities yet)");
    } else {
        println!(
            "{title} ({n}): {} of {} meet it ({}%)",
            c["meeting"], c["inScope"], c["percent"]
        );
    }
    for line in short_lines(c) {
        println!("{line}");
    }
    let since = &c["sinceStart"];
    for (label, key) in [("entities short", "entitiesShort"), ("measure", "measure")] {
        if let Some(x) = since.get(key) {
            let paid = x["from"].as_f64().unwrap_or(0.0) - x["now"].as_f64().unwrap_or(0.0);
            println!(
                "  {label}: {} → {} since {} (paid {}, {}% of the way)",
                x["from"],
                x["now"],
                since["recorded"].as_str().unwrap_or("?"),
                number(paid),
                x["percentDone"]
            );
        }
    }
    if since.is_null() {
        println!("  no recorded start: pass --baseline (written by report --update)");
    }
}

/// How many short entities a campaign's text names before pointing at `-o json` for the rest.
const SHORT_SHOWN: usize = 10;

/// The entities still short of a campaign, each with the gaps that keep it short: the first
/// [`SHORT_SHOWN`], then how many more `-o json` lists.
fn short_lines(c: &Value) -> Vec<String> {
    let short: Vec<(&String, &Value)> = c["entities"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, e)| e["meeting"] == false)
        .collect();
    let mut lines: Vec<String> = short
        .iter()
        .take(SHORT_SHOWN)
        .map(|(id, e)| {
            let gaps: Vec<&str> = e["gaps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if gaps.is_empty() {
                format!("  short: {id}")
            } else {
                format!("  short: {id} ({})", gaps.join("; "))
            }
        })
        .collect();
    if short.len() > SHORT_SHOWN {
        lines.push(format!(
            "  and {} more short (-o json lists every entity)",
            short.len() - SHORT_SHOWN
        ));
    }
    lines
}

/// A portal's manifest and derived state from one run of its in-image connectors (or its fixtures),
/// with derivation warnings printed to stderr. Returns the portal directory too.
pub fn live(
    path: &std::path::Path,
    fixtures: bool,
    skip: &[String],
) -> Result<(PathBuf, seikika_model::Manifest, Derived), String> {
    let (root, manifest, inputs) = live_inputs(path, fixtures, skip).map_err(|e| e.message)?;
    let derived = derive_live(&manifest, &inputs);
    Ok((root, manifest, derived))
}

pub(crate) fn live_inputs(
    path: &std::path::Path,
    fixtures: bool,
    skip: &[String],
) -> Result<
    (
        PathBuf,
        seikika_model::Manifest,
        seikika_store::InputSnapshot,
    ),
    EvaluationError,
> {
    live_inputs_skipping(path, fixtures, &evidence::Plan::default(), skip, |_| {
        skip.to_vec()
    })
}

/// [`live_inputs`], with the connectors to skip chosen once the manifest is loaded.
pub(crate) fn live_inputs_skipping(
    path: &std::path::Path,
    fixtures: bool,
    plan: &evidence::Plan,
    explicit_skip: &[String],
    skip: impl FnOnce(&seikika_model::Manifest) -> Vec<String>,
) -> Result<
    (
        PathBuf,
        seikika_model::Manifest,
        seikika_store::InputSnapshot,
    ),
    EvaluationError,
> {
    let src = crate::portal::with_schema(|| seikika_model::load::load(path))
        .map_err(|e| EvaluationError::at("manifest", e))?;
    let manifest =
        crate::portal::manifest_from(&src).map_err(|e| EvaluationError::at("manifest", e))?;
    let skip = skip(&manifest);
    let pruned = skip
        .iter()
        .filter(|n| !explicit_skip.contains(n))
        .cloned()
        .collect::<Vec<_>>();
    let cwd = plan
        .directory(path)
        .map_err(|e| EvaluationError::at("evidence", e))?;
    let imports = plan
        .prepare(&manifest, explicit_skip, &pruned)
        .map_err(|e| EvaluationError::at("evidence", e))?;
    if !fixtures {
        warn_off_pin_tools(&manifest);
    }
    let store = inputs(
        fixtures,
        &skip,
        &src.root,
        &manifest,
        cwd.as_deref(),
        Some(&imports),
    )?;
    Ok((src.root, manifest, store.snapshot()))
}

/// Tools found missing or off their pins, checked once per process before connectors first run.
static OFF_PIN_TOOLS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Say which declared tools are missing or at another version before connectors run them: their
/// findings then differ from CI's, and a missing one surfaces only as a connector error.
fn warn_off_pin_tools(manifest: &seikika_model::Manifest) {
    if OFF_PIN_TOOLS.get().is_some() {
        return;
    }
    let off: Vec<(String, String)> = crate::install::tool_pins(manifest)
        .into_iter()
        .filter_map(|(name, status)| status.err().map(|line| (name, line)))
        .collect();
    for (_, line) in &off {
        eprintln!(
            "WARN  {line}; connectors that run it may report what CI would not (seikika doctor)"
        );
    }
    let _ = OFF_PIN_TOOLS.set(off.into_iter().map(|(name, _)| name).collect());
}

/// A note for a regression summary when tools were off their pins in this run.
fn off_pin_note() -> String {
    match OFF_PIN_TOOLS.get() {
        Some(names) if !names.is_empty() => format!(
            "; tools not at their pins in this run ({}) may explain them: see the WARN lines or seikika doctor",
            names.join(", ")
        ),
        _ => String::new(),
    }
}

pub(crate) fn derive_live(
    manifest: &seikika_model::Manifest,
    inputs: &seikika_store::InputSnapshot,
) -> Derived {
    let derived = FullRecompute.recompute(manifest, inputs);
    for diag in &derived.diagnostics {
        eprintln!("WARN  {}: {} [{}]", diag.location, diag.message, diag.code);
    }
    derived
}

fn git(dir: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn check_revision_language_root(
    m: &seikika_model::Manifest,
    portal: &std::path::Path,
    worktree: &std::path::Path,
) -> Result<(), String> {
    if !m.requires_language_inventory() {
        return Ok(());
    }
    let configured = m.languages.as_ref().and_then(|l| l.root.as_deref());
    let checkout = seikika_languages::checkout_root(portal, configured);
    let actual = checkout
        .canonicalize()
        .map_err(|e| format!("language root {}: {e}", checkout.display()))?;
    let tree = worktree
        .canonicalize()
        .map_err(|e| format!("worktree {}: {e}", worktree.display()))?;
    if !actual.starts_with(tree) {
        return Err(format!(
            "language root {} is outside the Git worktree; use a report baseline to compare external sources",
            actual.display()
        ));
    }
    Ok(())
}

/// The portal's facts at another commit: the repository checked out at `rev` in a temporary
/// worktree, and the portal run there from the same relative directory.
pub fn live_at(
    path: &std::path::Path,
    fixtures: bool,
    skip: &[String],
    rev: &str,
) -> Result<(seikika_model::Manifest, Derived), String> {
    let here = std::env::current_dir().map_err(|e| e.to_string())?;
    let prefix = git(&here, &["rev-parse", "--show-prefix"])?;
    let top = PathBuf::from(git(&here, &["rev-parse", "--show-toplevel"])?);
    let tree = std::env::temp_dir().join(format!(
        "seikika-at-{}-{}",
        std::process::id(),
        seikika_exec::run::new_id("wt")
    ));
    git(
        &top,
        &[
            "worktree",
            "add",
            "--detach",
            "--quiet",
            &tree.to_string_lossy(),
            rev,
        ],
    )?;
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        here.join(path)
    };
    let portal = match abs
        .canonicalize()
        .unwrap_or(abs.clone())
        .strip_prefix(top.canonicalize().unwrap_or(top.clone()))
    {
        Ok(rel) => tree.join(rel),
        Err(_) => path.to_path_buf(),
    };
    let result = std::env::set_current_dir(tree.join(&prefix))
        .map_err(|e| format!("{}: {e}", tree.display()))
        .and_then(|()| live(&portal, fixtures, skip))
        .and_then(|(root, m, d)| {
            if !fixtures {
                check_revision_language_root(&m, &root, &tree)?;
            }
            Ok((m, d))
        });
    let _ = std::env::set_current_dir(&here);
    let _ = git(
        &top,
        &["worktree", "remove", "--force", &tree.to_string_lossy()],
    );
    result
}

/// The `--verdict` document: what a pipeline needs to decide, annotate and comment.
fn verdict_json(o: &Options, v: &Verdict, publish_case: impl Fn(&str) -> bool) -> Value {
    let list = |changes: &[Change]| {
        changes
            .iter()
            .map(|change| change.to_json(&publish_case))
            .collect::<Vec<_>>()
    };
    let mode = match (&o.baseline, o.ci, o.update) {
        (None, ..) => "report",
        (_, true, _) => "ci",
        (_, _, true) => "update",
        _ => "check",
    };
    let mut doc = json!({
        "format": "seikika-verdict/v1",
        "result": v.result,
        "exitCode": v.code,
        "mode": mode,
        "baseline": o.baseline.as_ref().map(|p| p.display().to_string()),
        "written": v.written,
        "unknownRules": v.unknown,
        "regressions": list(&v.comparison.regressions),
        "improvements": list(&v.comparison.improvements),
        "accepted": list(&v.accepted),
        "changes": list(&v.comparison.other),
    });
    if let Some(pin) = o.reader.digest() {
        doc["inputBundleSha256"] = json!(pin);
    }
    if !v.coverage.is_empty() {
        doc["coverage"] = json!(v.coverage);
    }
    if !v.held.is_empty() {
        doc["heldRegressions"] = json!(list(&v.held));
        doc["counterfactualResult"] = json!("regressed");
        doc["counterfactualExitCode"] = json!(1);
    }
    doc
}

/// An entity's string, number and boolean fields.
fn scalars(e: Option<&seikika_derive::Entity>) -> Map<String, Value> {
    e.into_iter()
        .flat_map(|e| &e.fields)
        .filter(|(_, v)| v.is_string() || v.is_number() || v.is_boolean())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Every failing rule, flat: what an agent fixes, sorted by scorecard, then largest measure (or
/// most evidence) first. `path` is the entity's `path` field when it has one; `fields` are its
/// scalar fields (strings, numbers, booleans), such as a file's `lines`.
fn failures(m: &seikika_model::Manifest, d: &Derived) -> Value {
    let mut rows = Vec::new();
    for sc in &m.scorecards {
        for (id, s) in d.scores.get(&sc.name).into_iter().flatten() {
            for (rule, outcome) in s.rules.iter().flatten() {
                if outcome != "fail" {
                    continue;
                }
                let def = sc.rules.iter().find(|r| &r.name == rule);
                let ev = s.evidence.get(rule).cloned().unwrap_or(Value::Null);
                let size = s
                    .measures
                    .get(rule)
                    .copied()
                    .or_else(|| ev.as_array().map(|a| a.len() as f64));
                rows.push((
                    sc.name.clone(),
                    -size.unwrap_or(0.0),
                    json!({
                        "scorecard": sc.name,
                        "rule": rule,
                        "entity": id,
                        "path": d.entities.get(id).and_then(|e| e.fields.get("path")),
                        "fields": scalars(d.entities.get(id)),
                        "sources": d.entities.get(id).map(|e| e.records.iter().map(|(conn, kind, ext)| {
                            json!({"connector": conn, "record": kind, "id": ext})
                        }).collect::<Vec<_>>()),
                        "measure": s.measures.get(rule).map(|x| number(*x)),
                        "evidence": ev,
                        "fix": def.and_then(|r| r.fix.as_deref()),
                    }),
                ));
            }
        }
    }
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2["entity"].as_str().cmp(&b.2["entity"].as_str()))
    });
    Value::Array(rows.into_iter().map(|r| r.2).collect())
}

/// Set once from the command line, read where connectors run (`inputs` has several callers).
static TIMINGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CACHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn timing(what: &str, since: std::time::Instant, note: &str) {
    if TIMINGS.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "timing  {what}: {:.1} s{note}",
            since.elapsed().as_secs_f64()
        );
    }
}

/// Run `seikika report` with `o` and return its exit code: 0 when the gate passes, 1 on a
/// regression or incomplete coverage, 2 on an error (the verdict file says which).
pub fn run(o: &Options) -> ExitCode {
    if o.bundled()
        && let Err(e) = bundle::validate_options(o)
    {
        // Even an error verdict could overwrite the private input.
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }
    if o.plan_inputs {
        return bundle::explain(o);
    }
    TIMINGS.store(o.timings, std::sync::atomic::Ordering::Relaxed);
    CACHE.store(o.cache, std::sync::atomic::Ordering::Relaxed);
    let started = std::time::Instant::now();
    let code = run_options(o);
    timing("report", started, "");
    code
}

/// Run the report and print or record errors as configured.
fn run_options(o: &Options) -> ExitCode {
    match execute(o) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            save_verdict(
                o,
                &json!({"format":"seikika-verdict/v1","result":"error","exitCode":2,"message":message}),
            );
            ExitCode::from(2)
        }
    }
}

fn save_verdict(o: &Options, doc: &Value) {
    if let Some(p) = &o.verdict
        && let Err(e) = std::fs::write(p, seikika_derive::pyjson::pretty(doc))
    {
        eprintln!("error: {}: {e}", p.display());
    }
}

impl Options {
    fn bundled(&self) -> bool {
        self.input_plan.is_some()
            || self.capture_inputs.is_some()
            || self.reader.requested()
            || self.export.requested()
    }

    fn proposes_update(&self) -> bool {
        self.update || self.preview_update
    }

    fn summary_only(&self) -> bool {
        !self.tree
            && self.output.is_none()
            && self.out.is_none()
            && (self.baseline.is_some() || self.against.is_some())
    }
}

fn evaluate_report(o: &Options) -> Result<tree::Evaluation, String> {
    let plan = evidence::Plan::read(
        o.fixtures || o.cache || o.against.is_some() || o.proposes_update() || !o.accept.is_empty(),
    )?;
    if o.tree
        && o.output
            .as_deref()
            .is_some_and(|format| !matches!(format, "snapshot" | "html" | "web"))
    {
        return Err("--tree supports -o snapshot, html or web".into());
    }
    if o.tree || o.bundled() {
        return tree::evaluate(o, &plan);
    }
    let (root, manifest, inputs) = if o.portable.enabled() {
        portable::collect(o)?
    } else {
        live_inputs_skipping(&o.path, o.fixtures, &plan, &o.skip, |_| o.skip.clone())
            .map_err(|e| e.message)?
    };
    let started = std::time::Instant::now();
    let derived = derive_live(&manifest, &inputs);
    timing("scoring", started, "");
    Ok(tree::Evaluation {
        root,
        manifest,
        derived,
        children: Vec::new(),
        as_of: seikika_store::oldest_observation(&inputs),
        federated: None,
        publications: None,
    })
}

/// Every report source of a portal, each read once now: an offline report has no server to
/// read them again later. A remote git source is cloned under the state directory.
pub(crate) fn read_publications(
    root: &std::path::Path,
    m: &seikika_model::Manifest,
) -> ReportPublications {
    let publications = ReportPublications::load(root, m);
    // An offline report is read by the public: say which sources it leaves out, and why.
    let private: Vec<&str> = m
        .federation
        .iter()
        .flat_map(|f| &f.report_sources)
        .filter(|(_, s)| {
            seikika_model::sources::Audience::of(s)
                .is_ok_and(|a| a != seikika_model::sources::Audience::Public)
        })
        .map(|(key, _)| key.as_str())
        .collect();
    if !private.is_empty() {
        eprintln!(
            "NOTE  report sources {} are not public (a source's audience is admins unless it \
             says otherwise): an offline report leaves them out; set audience: public to \
             publish one",
            private.join(", ")
        );
    }
    let pending = m
        .federation
        .iter()
        .flat_map(|f| f.report_sources.values())
        .any(|s| s.path.is_none() || s.git.is_some());
    if pending {
        let dir = seikika_api::actions::served_dir(&m.portal.name);
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => {
                let public = seikika_api::report::Viewer::default();
                rt.block_on(publications.refresh_for(true, &dir, Some(&public)));
            }
            Err(e) => eprintln!("WARN  report sources: {e}"),
        }
    }
    publications
}

/// The offline report document: the evaluation, its components and its sources, stamped with
/// the oldest observation below it so a parent can tell how old the data is.
pub(crate) fn offline_snapshot(
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    children: Vec<Value>,
    as_of: Option<&str>,
) -> Result<Value, String> {
    snapshot(m, d, starts, children, as_of, &read_publications(root, m))
}

fn publish(
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    children: Vec<Value>,
    as_of: Option<&str>,
    frozen: Option<&ReportPublications>,
) -> Result<Value, String> {
    let Some(publications) = frozen else {
        return offline_snapshot(root, m, d, starts, children, as_of);
    };
    let mut report = snapshot(m, d, starts, children, as_of, publications)?;
    seikika_api::report::remove_child_actions(&mut report);
    Ok(report)
}

fn snapshot(
    m: &seikika_model::Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    children: Vec<Value>,
    as_of: Option<&str>,
    publications: &ReportPublications,
) -> Result<Value, String> {
    let mut report = component_snapshot(m, d, starts, publications, children)?;
    report["publication"] =
        seikika_api::report::publication_block(&m.portal.name, None, as_of, &report);
    Ok(report)
}

fn check_gate_language_inventory(
    o: &Options,
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
) -> Result<(), String> {
    if (o.baseline.is_none() && o.against.is_none()) || !m.requires_language_inventory() {
        return Ok(());
    }
    // Even an empty scan emits its repository unit.
    if !d.entities.contains_key("unit:repository/.") {
        let source = if o.fixtures {
            "include the repository unit in the seikika-languages fixtures"
        } else {
            "run the report with the seikika-languages connector enabled"
        };
        return Err(format!(
            "language inventory is required for this ratchet; {source}"
        ));
    }
    if o.against.is_some() && !o.fixtures {
        let top = git(root, &["rev-parse", "--show-toplevel"])?;
        check_revision_language_root(m, root, std::path::Path::new(&top))?;
    }
    Ok(())
}

fn gate_verdict(
    o: &Options,
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    decisions: &LocalDecisions,
    coverage: BTreeMap<String, coverage::Coverage>,
) -> Result<Verdict, String> {
    check_gate_language_inventory(o, root, m, d)?;
    let holds = decisions.holds(m);
    let advisory = advisory(m);
    let blocked = coverage
        .iter()
        .any(|(card, row)| row.status != "complete" && !advisory.contains(card));
    let mut v = match (&o.baseline, &o.against) {
        (_, Some(rev)) => against(o, rev, m, d, now, &holds)?,
        (Some(path), None) => ratchet(o, path, m, d, now, blocked, &holds)?,
        (None, None) if !o.accept.is_empty() => {
            return Err("--accept needs --baseline and --update".into());
        }
        (None, None) => Verdict::new(now, Map::new()),
    };
    if blocked && v.code == 0 {
        v.result = "incomplete";
        v.code = 1;
    }
    v.coverage = coverage;
    for (card, row) in &v.coverage {
        v.summary.push_str(&row.summary(card));
    }
    Ok(v)
}

/// `-o standard`: STANDARD.md comes from the manifest alone, so no connector runs and no gate.
fn standard_only(o: &Options) -> Result<ExitCode, String> {
    if o.portable.enabled() {
        return Err("-o standard does not consume observations".into());
    }
    let gate = o.against.is_some()
        || o.update
        || o.ci
        || o.fail_on_unknown
        || !o.accept.is_empty()
        || o.verdict.is_some()
        || o.html.is_some();
    if gate {
        return Err(concat!(
            "-o standard describes the manifest: it runs no gate and writes no page ",
            "(--against, --update, --ci, --fail-on-unknown, --accept, --verdict, --html)"
        )
        .into());
    }
    let src = seikika_model::load::load(&o.path).map_err(|e| format!("manifest: {e}"))?;
    let m = crate::portal::manifest_from(&src).map_err(|e| format!("manifest: {e}"))?;
    let body = standard(o, &m);
    match &o.out {
        Some(p) => std::fs::write(p, body).map_err(|e| format!("{}: {e}", p.display()))?,
        None => print!("{body}"),
    }
    Ok(ExitCode::SUCCESS)
}

/// Return true when web output or the summary completes the report.
fn write_web_or_summary(o: &Options, output: &str, web: &str, v: &Verdict) -> Result<bool, String> {
    let summary = &v.summary;
    if let Some(p) = &o.html {
        std::fs::write(p, html_page(web)).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    if output == "web" {
        let dir = o
            .out
            .as_ref()
            .ok_or("-o web writes a directory; pass --out DIR")?;
        write_web_parts(dir, web)?;
        eprint!("{summary}");
        return Ok(true);
    }
    if o.summary_only() {
        print!("{summary}");
        if v.code != 0 && !o.preview_update {
            println!("every scorecard: add -o md, or --out FILE");
        }
        return Ok(true);
    }
    Ok(false)
}

fn execute(o: &Options) -> Result<ExitCode, String> {
    if o.output.as_deref() == Some("standard") && !o.tree {
        return standard_only(o);
    }
    let tree::Evaluation {
        root,
        manifest: m,
        derived: mut d,
        children,
        as_of,
        federated,
        publications,
    } = evaluate_report(o)?;
    let coverage = coverage::evaluate(&root, &m, &mut d);
    let now = results(&m, &d, &advisory(&m))?;
    let decisions = LocalDecisions::load(&root, decision_time())
        .map_err(|e| format!("standard decisions: {e}"))?;
    let v = gate_verdict(o, &root, &m, &d, &now, &decisions, coverage)?;
    if o.verdict.is_some() {
        save_verdict(o, &verdict_json(o, &v, |_| true));
    }
    let (code, summary) = (ExitCode::from(v.code), &v.summary);
    let output = o
        .output
        .as_deref()
        .unwrap_or(if o.tree { "snapshot" } else { "md" });
    let web = if o.html.is_some() || matches!(output, "web" | "html" | "snapshot") {
        let mut snapshot = publish(
            &root,
            &m,
            &d,
            &v.starts,
            children,
            as_of.as_deref(),
            publications.as_ref(),
        )?;
        // Who published this report, when the portal declares an identity and its provider's
        // environment is here (docs/design/portal-identity.md). A local run claims nothing.
        if !o.bundled()
            && let Some(publisher) = seikika_api::identity::claim(&m, &root)
                .map_err(|e| format!("portal identity: {e}"))?
        {
            snapshot["publication"]["publisher"] = publisher;
        }
        if let Some(f) = federated {
            snapshot["federated"] = f;
        }
        snapshot.to_string()
    } else {
        String::new()
    };
    if write_web_or_summary(o, output, &web, &v)? {
        return Ok(code);
    }
    let body = match output {
        "json" => report_json(o, &m, &d, &now, &v, &decisions),
        "failures" => seikika_derive::pyjson::pretty(&failures(&m, &d)),
        "standard" => standard(o, &m),
        "html" => html_page(&web),
        "snapshot" if o.tree => web,
        "md" => markdown_body(o, &m, &d, &v, &decisions),
        other => {
            return Err(format!(
                "-o {other}: expected md, json, failures, standard, html or web"
            ));
        }
    };
    match &o.out {
        Some(p) => std::fs::write(p, body).map_err(|e| format!("{}: {e}", p.display()))?,
        None => print!("{body}"),
    }
    eprint!("{summary}");
    Ok(code)
}

/// The Markdown report: every scorecard, then expected subject coverage and the portal's own
/// standard decisions where there are any.
fn markdown_body(
    o: &Options,
    m: &seikika_model::Manifest,
    d: &Derived,
    v: &Verdict,
    decisions: &LocalDecisions,
) -> String {
    let mut body = markdown(m, d, o.all);
    if !v.coverage.is_empty() {
        body.push_str("\n## Expected subject coverage\n\n");
        for (card, row) in &v.coverage {
            body.push_str("- ");
            body.push_str(&row.summary(card));
        }
    }
    if let Some(local) = decisions.publication(d, m, |_, _| true) {
        decisions_md(&mut body, &local);
    }
    body
}

fn report_json(
    options: &Options,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    v: &Verdict,
    decisions: &LocalDecisions,
) -> String {
    let dir = if options.path.is_dir() {
        Some(options.path.as_path())
    } else {
        options.path.parent()
    };
    let revision = dir
        .filter(|_| !options.portable.enabled() && !options.bundled())
        .and_then(|p| {
            Command::new("git")
                .arg("-C")
                .arg(p)
                .args(["rev-parse", "--verify", "HEAD"])
                .output()
                .ok()
        })
        .filter(|r| r.status.success())
        .map(|r| String::from_utf8_lossy(&r.stdout).trim().to_owned());
    let mut doc = json!({
        "format":FORMAT,
        "sourceRevision":revision,
        "fixtures":options.fixtures,
        "skippedConnectors":options.skip,
        "portal":m.portal.name,
        "snapshot":d.snapshot,
        "scores":d.scores,
        "results":now,
        "campaigns":campaign_defs(m,d,&v.starts)
    });
    if let Some(pin) = options.reader.digest() {
        doc["inputBundleSha256"] = json!(pin);
    }
    if !v.coverage.is_empty() {
        doc["coverage"] = json!(v.coverage);
    }
    if let Some(publication) = decisions.publication(d, m, |_, _| true) {
        doc["rebellion"] = publication;
    }
    if !v.held.is_empty() {
        // A local hold can apply even when the adopter keeps its case private. Export
        // only attribution already visible in the report's published assignment rows.
        let visible: BTreeSet<&str> = doc["rebellion"]["assignments"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|assignment| assignment["cases"].as_array())
            .flatten()
            .filter_map(|case| case["caseId"].as_str())
            .collect();
        doc["gateVerdict"] = verdict_json(options, v, |id| visible.contains(id));
    }
    if !d.comparisons.is_empty() {
        doc["comparisons"] = json!(d.comparisons);
    }
    seikika_derive::pyjson::pretty(&doc)
}

fn decisions_md(body: &mut String, local: &Value) {
    body.push_str("\n## Standard decisions\n\n");
    for row in local["assignments"].as_array().into_iter().flatten() {
        for case in row["cases"].as_array().into_iter().flatten() {
            let field = |v: &Value| inline_code(v.as_str().unwrap_or("unknown"));
            body.push_str(&format!(
                "- {} for {} · {} · observed {} · {} · gate {} · review {}\n",
                field(&row["standard"]),
                field(&row["scope"]),
                field(&case["caseId"]),
                field(&row["observed"]),
                field(&case["stance"]),
                field(&case["gate"]),
                field(&case["review"])
            ));
        }
    }
    if local["assignments"]
        .as_array()
        .into_iter()
        .flatten()
        .all(|a| a["cases"].as_array().is_none_or(Vec::is_empty))
    {
        body.push_str("No declarations in the published assignments.\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_connector_that_failed_is_named_at_once() {
        assert!(connector_failures(Vec::new()).is_ok());
        let one = connector_failures(vec![("tokei", "not found".into())]).unwrap_err();
        assert_eq!(one.message, "not found");
        let two = connector_failures(vec![
            ("tokei", "not found".into()),
            ("scim", "no token".into()),
        ])
        .unwrap_err();
        assert_eq!(two.connector.as_deref(), Some("tokei"));
        assert_eq!(
            two.message,
            "not found\nno token\n--skip tokei,scim leaves all of these out"
        );
    }

    #[test]
    fn a_live_language_inventory_does_not_reuse_a_checkout_cache_entry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let reuse = (root.join("cache"), "same checkout".to_owned());
        let program = root.join("missing-connector").display().to_string();
        let name = seikika_model::reserved::LANGUAGES;
        let connector: seikika_model::manifest::Connector = serde_json::from_value(json!({
            "name": name, "package": program, "runtime": "in-image",
            "records": ["language", "unit"]
        }))
        .unwrap();
        let config = seikika_api::connectors::resolve_config(name, &Value::Null);
        let run = cache::Run {
            name,
            program: &program,
            config: &config,
            kinds: &connector.records,
            cwd: Some(root),
        };
        let key = cache::key(&run, &reuse.1);
        cache::store(&reuse.0, &key, &[]);
        assert!(cache::load(&reuse.0, &key).is_some());
        // Attempt a real resync even though this cache entry could have satisfied it.
        let error = resync_one(&connector, Some(&reuse), root, Some(root)).unwrap_err();
        assert!(error.contains("missing-connector"), "{error}");
    }

    #[test]
    fn a_revision_language_root_must_belong_to_the_worktree_being_scored() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        let portal = worktree.join(".seikika");
        std::fs::create_dir_all(&portal).unwrap();
        let mut manifest: seikika_model::Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "test", "owner": "group:owners", "seikika": ">=0.1"},
            "scorecards": [{
                "name": "coverage", "kind": "Language", "owner": "group:owners",
                "levels": ["bronze"], "rules": [], "ratchet": {"newEntitiesAtLeast": "bronze"}
            }],
            "languages": {"root": ".."}
        }))
        .unwrap();
        check_revision_language_root(&manifest, &portal, &worktree).unwrap();
        manifest.languages.as_mut().unwrap().root = Some("../..".into());
        let error = check_revision_language_root(&manifest, &portal, &worktree).unwrap_err();
        assert!(error.contains("outside the Git worktree"), "{error}");
    }

    #[test]
    fn a_slow_connector_notice_names_the_connectors_and_the_skip_that_leaves_them_out() {
        assert_eq!(
            slow_connector_notice(&["runner".into()], 15),
            "seikika: still running connector runner after 15 s; --skip runner leaves it out"
        );
        assert_eq!(
            slow_connector_notice(&["github-actions".into(), "runner".into()], 75),
            "seikika: still running connectors github-actions, runner after 75 s; \
             --skip github-actions,runner leaves them out"
        );
    }

    #[test]
    fn the_slow_connector_watch_stops_when_the_connectors_are_done() {
        let running = std::sync::Mutex::new(BTreeSet::from(["slow".to_string()]));
        let (done, finished) = std::sync::mpsc::channel();
        drop(done);
        let start = std::time::Instant::now();
        watch_slow_connectors(&running, &finished);
        assert!(start.elapsed() < std::time::Duration::from_millis(100));
    }

    #[cfg(unix)]
    #[test]
    fn a_connector_that_exits_without_completing_fails_the_report() {
        let error = resync("broken", "true", &json!({}), &["repo".into()], None).unwrap_err();
        assert!(error.contains("connector broken: expected connector registration"));
    }

    #[test]
    fn inline_code_survives_backticks() {
        assert_eq!(inline_code("plain"), "`plain`");
        assert_eq!(inline_code("run `ruff` alone"), "``run `ruff` alone``");
        assert_eq!(inline_code("`x`"), "`` `x` ``");
    }

    fn progress(
        in_scope: usize,
        meeting: usize,
        measure: Option<f64>,
    ) -> seikika_derive::CampaignProgress {
        seikika_derive::CampaignProgress {
            status: "active".into(),
            track: None,
            target_percent: 100,
            in_scope,
            meeting,
            percent: 0,
            on_target: false,
            measure,
            milestones: vec![],
            entities: BTreeMap::new(),
        }
    }

    #[test]
    fn paydown_is_measured_from_the_recorded_start() {
        let start = json!({"start": "2026-11-21", "recorded": "2026-11-21", "inScope": 400, "short": 40, "measure": 120});
        let p = paydown(&start, &progress(400, 361, Some(114.0)));
        assert_eq!(
            p,
            json!({"start": "2026-11-21", "recorded": "2026-11-21",
                   "entitiesShort": {"from": 40, "now": 39, "percentDone": 2.5},
                   "measure": {"from": 120, "now": 114, "percentDone": 5.0}})
        );
        // Backwards is negative, not hidden.
        assert_eq!(
            paydown(&start, &progress(400, 359, Some(126.0)))["measure"]["percentDone"],
            json!(-5.0)
        );
        // Without a measure, only entities short of the goal.
        let start = json!({"start": null, "inScope": 10, "short": 4});
        let p = paydown(&start, &progress(10, 7, None));
        assert!(p.get("measure").is_none());
        assert_eq!(p["entitiesShort"]["percentDone"], json!(25.0));
        // Nothing to pay down: done.
        assert_eq!(
            paydown(&json!({"short": 0}), &progress(3, 3, None))["entitiesShort"]["percentDone"],
            json!(100.0)
        );
    }

    #[test]
    fn the_static_overview_keeps_public_metadata_and_omits_owner_only_fields() {
        let manifest = serde_norway::from_str(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: t, owner: group:a, seikika: '>=0.1'}
kinds:
- name: Service
  identityFrom: [connector:ws]
  sources: {default: [connector:ws]}
  fields:
    title: {type: string}
    grafanaUrl: {type: string, facet: public}
    runbookUrl: {type: string, facet: owner}
    ownership: {type: object}
",
        )
        .unwrap();
        let fields = json!({
            "title": "Checkout",
            "grafanaUrl": "https://example.com/grafana",
            "runbookUrl": "https://example.com/private",
            "ownership": {"owner": "group:payments", "status": "verified", "evidence": "internal"}
        });
        let snapshot = Derived {
            entities: BTreeMap::from([(
                "service:checkout".into(),
                seikika_derive::Entity {
                    kind: "Service".into(),
                    fields: fields.as_object().unwrap().clone(),
                    provenance: BTreeMap::new(),
                    inbound: BTreeMap::new(),
                    records: Vec::new(),
                },
            )]),
            ..Derived::default()
        };
        let overview = public_entity_overviews(&manifest, &snapshot);
        assert_eq!(
            overview["service:checkout"],
            json!({
                "title": "Checkout",
                "grafanaUrl": "https://example.com/grafana",
                "ownership": {"owner": "group:payments", "status": "verified"}
            })
        );
    }

    #[test]
    fn the_html_page_contains_the_astro_mount_and_inlined_data() {
        let data = r#"{"portal":"Demo","snapshot":"s","catalog":{},"scorecards":{},"scores":{}}"#;
        let page = html_page(data);
        assert!(page.contains("id=\"seikika-report-root\""));
        assert!(page.contains(data));
        let expected = include_str!("../report-dist/report.html")
            .replace(
                "/*CLIENT*/",
                include_str!("../report-dist/seikika-report.js"),
            )
            .replace("/*DATA*/", data);
        assert!(page == expected, "CLI export differs from the Astro report");
        assert!(!page.contains("/*CLIENT*/"));
        assert!(!page.contains("/*DATA*/"));
        assert!(!page.contains("src=\"/_astro/"));
    }

    #[test]
    fn a_closing_script_tag_in_the_data_cannot_break_out_of_the_json_script() {
        let page = html_page(r#"{"portal":"</script>"}"#);
        assert!(page.contains(r#"{"portal":"\u003c/script>"}"#));
        assert!(!page.contains(r#"{"portal":"</script>"}"#));
    }

    #[test]
    fn web_output_writes_the_client_the_json_and_the_page() {
        let dir = std::env::temp_dir().join(format!("seikika-report-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = r#"{"portal":"Demo"}"#;
        write_web_parts(&dir, data).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("seikika-report.js")).unwrap(),
            include_str!("../report-dist/seikika-report.js")
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("report.json")).unwrap(),
            data
        );
        let page = std::fs::read_to_string(dir.join("index.html")).unwrap();
        assert!(page.contains("id=\"seikika-report-root\""));
        assert!(page.contains(data));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unassessed_lists_entities_no_assessment_points_at() {
        let m: seikika_model::Manifest = serde_norway::from_str(
            r"
apiVersion: seikika.com/v1alpha1
portal: {name: t, owner: group:a, seikika: '>=0.1'}
kinds:
  - name: Crate
    identityFrom: [connector:ws]
    sources: {default: [connector:ws]}
    fields:
      reviewFailing:
        type: list
        computed: 'inbound.assesses.size() == 0 ? [] : inbound.assesses[0].failing'
    map: [{from: ws/crate, id: record.id, set: record}]
  - name: Assessment
    reserved: true
    identityFrom: [connector:ws]
    sources: {default: [connector:ws]}
    fields:
      failing: {type: list}
    relations:
      assesses: {to: Crate}
    map: [{from: ws/assessment, id: record.id, set: record, relations: {assesses: '[record.of]'}}]
scorecards:
  - name: crate
    kind: Crate
    owner: group:a
    levels: [bronze]
    rules:
      - {name: reviewed, level: bronze, check: entity.reviewFailing.size() == 0}
",
        )
        .unwrap();
        let rec = |kind: &str, data: Value| seikika_store::Record {
            connector: "ws".into(),
            kind: kind.into(),
            external_id: data["id"].as_str().unwrap().into(),
            data,
            observed_at: None,
        };
        let inputs = seikika_store::InputSnapshot {
            version: 1,
            records: vec![
                rec("crate", json!({"id": "crate:a"})),
                rec("crate", json!({"id": "crate:b"})),
                rec(
                    "assessment",
                    json!({"id": "assessment:a", "of": "crate:a", "failing": []}),
                ),
            ],
            native: vec![],
        };
        let d = FullRecompute.recompute(&m, &inputs);
        assert_eq!(d.scores["crate"]["crate:b"].level, "bronze");
        assert_eq!(
            Value::Object(unassessed(&m, &d)),
            json!({"crate": ["crate:b"]})
        );
    }

    /// A campaign's text names the entities still short with their gaps, the first ten of them,
    /// and points at `-o json` for the rest (#317).
    #[test]
    fn campaign_text_names_the_entities_still_short() {
        let mut entities = serde_json::Map::new();
        entities.insert("thing:done".into(), json!({"meeting": true}));
        for i in 0..12 {
            entities.insert(
                format!("thing:t{i:02}"),
                json!({"meeting": false, "gaps": ["testing:atLeast bronze (none)"]}),
            );
        }
        entities.insert("thing:quiet".into(), json!({"meeting": false}));
        let lines = short_lines(&json!({"entities": entities}));
        assert_eq!(lines.len(), SHORT_SHOWN + 1, "{lines:#?}");
        assert_eq!(lines[0], "  short: thing:quiet");
        assert_eq!(
            lines[1],
            "  short: thing:t00 (testing:atLeast bronze (none))"
        );
        assert!(!lines.iter().any(|l| l.contains("thing:done")));
        assert_eq!(
            lines[SHORT_SHOWN],
            "  and 3 more short (-o json lists every entity)"
        );
        assert!(short_lines(&json!({"entities": {"thing:done": {"meeting": true}}})).is_empty());
    }
}
