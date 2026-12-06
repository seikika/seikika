//! `seikika report`: score a repository locally, without a server (docs/design/seikika-for-seikika.md
//! F1, F4; docs/design/ratchets.md). Runs the portal's in-image connectors once (a resync
//! each), recomputes, and prints every scorecard with the evidence for failing rules — as Markdown,
//! JSON, one self-contained HTML page, or a directory for an Astro host.
//!
//! With `--baseline FILE` it is a ratchet in the manner of Betterer's `.betterer.results`: the file
//! records each entity's level and failing rules with their evidence counts. A rule that starts
//! failing, or a failing rule whose evidence grows, is a regression (exit 1). `--update` records
//! improvements; `--ci` also fails when the file is out of date, so the committed file always
//! matches the code.

use seikika_api::report::rebellion::{LocalDecisions, now as decision_time};
use seikika_api::report::{
    ReportPublications, campaign_defs, component_snapshot, is_peer, number, paydown, title_of,
};
#[cfg(test)]
use seikika_api::report::{public_entity_overviews, unassessed};
use seikika_derive::{Derived, DerivedState, FullRecompute};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

mod cache;
mod connector;
mod coverage;
pub(crate) mod tree;
use connector::resync;

/// Command-line options for producing and checking a local report.
#[derive(clap::Args)]
pub struct Options {
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    pub path: PathBuf,
    /// Evaluate trusted local component portals and compose their offline publication.
    /// Outputs snapshot JSON (default), html or web. --baseline applies to the root only.
    #[arg(long, conflicts_with_all = ["against", "accept", "update", "ci", "verdict", "fail_on_unknown", "all"])]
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
    cwd: Option<&std::path::Path>,
) -> Result<Vec<Value>, String> {
    let started = std::time::Instant::now();
    let program = seikika_api::connectors::binary_for(&c.package);
    let config =
        seikika_api::connectors::resolve_config(&c.name, c.config.as_ref().unwrap_or(&Value::Null));
    let run = cache::Run {
        name: &c.name,
        program: &program,
        config: &config,
        kinds: &c.records,
        cwd,
    };
    let key = reuse.map(|(_, state)| cache::key(&run, state));
    if let (Some((dir, _)), Some(key)) = (reuse, &key)
        && let Some(batch) = cache::load(dir, key)
    {
        timing(&format!("connector {}", c.name), started, " (cached)");
        return Ok(batch);
    }
    let result = resync(&c.name, &program, &config, &c.records, cwd);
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
) -> Result<seikika_store::MemStore, EvaluationError> {
    if fixtures {
        return seikika_store::load_fixtures(root).map_err(|e| EvaluationError::at("fixtures", e));
    }
    let jobs: Vec<_> = m
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image" && !skip.contains(&c.name))
        .collect();
    for c in m.connectors.iter().filter(|c| c.runtime != "in-image") {
        eprintln!(
            "seikika report: skipping remote connector {} (it pushes to a server)",
            c.name
        );
    }
    let reuse = CACHE
        .load(std::sync::atomic::Ordering::Relaxed)
        .then(|| Some((cache::dir()?, cache::checkout(cwd.unwrap_or(root))?)))
        .flatten();
    let results: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|c| {
                let reuse = reuse.as_ref();
                let handle = scope.spawn(move || resync_one(c, reuse, cwd));
                (&c.name, handle)
            })
            .collect();
        handles
            .into_iter()
            .map(|(name, handle)| {
                (
                    name,
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("connector thread panicked".into())),
                )
            })
            .collect()
    });
    let mut store = seikika_store::MemStore::new();
    for (name, result) in results {
        let batch = result.map_err(|message| EvaluationError {
            stage: "connector",
            connector: Some(name.clone()),
            message,
        })?;
        store.ingest(name, &batch);
    }
    Ok(store)
}

/// The ratchet's view of the results: level and failing rules with evidence counts (null when the
/// evidence isn't a list), per scorecard and entity.
fn results(d: &Derived, advisory: &BTreeSet<String>) -> Value {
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
    Value::Object(cards)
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

/// Give each regression whose evidence grew the keys `before` recorded for that rule.
fn mark_known(regressions: &mut [Change], before: &Value) {
    for r in regressions.iter_mut().filter(|r| r.whole_evidence) {
        let [rule] = r.rules.as_slice() else { continue };
        if let Some(keys) = before[&r.scorecard][&r.entity][rule].as_array() {
            r.known = Some(
                keys.iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect(),
            );
        }
    }
}

/// How many rule outcomes in `results` are `unknown`.
fn unknown_count(results: &Value) -> usize {
    results
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, rows)| rows.as_object().into_iter().flatten())
        .map(|(_, row)| row["unknown"].as_array().map_or(0, Vec::len))
        .sum()
}

#[derive(Default)]
struct Comparison {
    regressions: Vec<Change>,
    improvements: Vec<Change>,
    other: Vec<Change>,
}

/// One difference from the baseline, on one entity of one scorecard. A regression also carries
/// its root cause (crate::causes): the rule's evidence and how to reproduce it, and for an
/// aggregate (a repository level) the constituent scorecards that fell and the entities that
/// made them fall.
#[derive(Debug, Clone, Default)]
pub(crate) struct Change {
    pub(crate) scorecard: String,
    pub(crate) entity: String,
    pub(crate) message: String,
    /// The rules this change is about (empty: every failing rule of the entity).
    pub(crate) rules: Vec<String>,
    /// What the rule found and how to see it with the tool alone.
    pub(crate) detail: Vec<String>,
    /// For an aggregate: the changes below it that caused it.
    pub(crate) causes: Vec<Change>,
    /// Show every evidence item, not the first few: the evidence grew, and the baseline keeps
    /// only counts, so the new item can be anywhere in the list.
    pub(crate) whole_evidence: bool,
    /// The keys of the rule's evidence in the baseline (crate::causes::evidence_key), when it
    /// recorded them: the detail then marks the new items instead of showing the whole list.
    pub(crate) known: Option<Vec<String>>,
    /// Local decision IDs authorizing a hold of this exact regression.
    pub(crate) hold_cases: Vec<String>,
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} · {}: {}", self.scorecard, self.entity, self.message)
    }
}

impl Change {
    fn to_json(&self, publish_case: &dyn Fn(&str) -> bool) -> Value {
        let mut v =
            json!({"scorecard": self.scorecard, "entity": self.entity, "message": self.message});
        if !self.hold_cases.is_empty() {
            let cases: Vec<_> = self
                .hold_cases
                .iter()
                .filter(|id| publish_case(id))
                .collect();
            v["holdCases"] = json!(cases);
            v["rules"] = json!(self.rules);
        }
        if !self.detail.is_empty() {
            v["detail"] = json!(self.detail);
        }
        if !self.causes.is_empty() {
            v["causes"] = Value::Array(
                self.causes
                    .iter()
                    .map(|cause| cause.to_json(publish_case))
                    .collect(),
            );
        }
        v
    }

    /// The change, then its detail and causes, indented under it.
    pub(crate) fn lines(&self, mark: &str, depth: usize) -> Vec<String> {
        let pad = "  ".repeat(depth);
        let head = if depth == 0 {
            format!("{mark} {self}")
        } else {
            format!("{pad}↳ {self}")
        };
        let mut out = vec![head];
        for d in &self.detail {
            out.push(format!("{pad}    {d}"));
        }
        for c in &self.causes {
            out.extend(c.lines(mark, depth + 1));
        }
        out
    }
}

/// Where a change is: a scorecard and an entity.
struct At<'a> {
    card: &'a str,
    id: &'a str,
}

impl At<'_> {
    fn say(&self, message: String) -> Change {
        Change {
            scorecard: self.card.to_owned(),
            entity: self.id.to_owned(),
            message,
            ..Change::default()
        }
    }

    /// A change about one rule.
    fn about(&self, rule: &str, message: String) -> Change {
        Change {
            rules: vec![rule.to_owned()],
            ..self.say(message)
        }
    }
}

/// Per scorecard: its levels, and the level new entities must reach (`ratchet.newEntitiesAtLeast`).
type NewPolicy = BTreeMap<String, (Vec<String>, String)>;

fn new_policy(m: &seikika_model::Manifest) -> NewPolicy {
    m.scorecards
        .iter()
        .filter_map(|sc| {
            let min = sc.ratchet.as_ref()?.get("newEntitiesAtLeast")?.as_str()?;
            Some((sc.name.clone(), (sc.levels.clone(), min.to_owned())))
        })
        .collect()
}

/// Scorecards whose new-entity floor is their top level: every entity must pass every rule, so
/// the baseline records only those that don't. A file that is clean, new or not, adds nothing to
/// it, so adding clean files never makes the baseline stale.
fn compact_cards(m: &seikika_model::Manifest) -> BTreeSet<String> {
    m.scorecards
        .iter()
        .filter(|sc| {
            let floor = sc
                .ratchet
                .as_ref()
                .and_then(|r| r["newEntitiesAtLeast"].as_str());
            floor.is_some() && floor == sc.levels.last().map(String::as_str)
        })
        .map(|sc| sc.name.clone())
        .collect()
}

/// An entity a scorecard skips (exempt or out of scope) and says nothing else about.
fn skipped_only(row: &Value) -> bool {
    row.as_object()
        .is_some_and(|o| o.len() == 1 && o.get("level").is_some_and(|l| l == "skipped"))
}

/// `results` without skipped-only entities (D01M94WTBR0D754M0GZ3H6W3AVV): the baseline never
/// stores them, and one written before that rule stores them without being stale.
fn without_skipped(results: &Value) -> Value {
    let mut out = results.clone();
    for rows in out.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        if let Some(rows) = rows.as_object_mut() {
            rows.retain(|_, row| !skipped_only(row));
        }
    }
    out
}

/// The results as the baseline stores them: no skipped-only entities, and compact scorecards
/// keep only entities with a failing, unknown or waived rule.
fn compacted(now: &Value, compact: &BTreeSet<String>) -> Value {
    let mut out = without_skipped(now);
    for card in compact {
        if let Some(rows) = out.get_mut(card).and_then(Value::as_object_mut) {
            rows.retain(|_, row| {
                row.get("failing").is_some()
                    || row.get("unknown").is_some()
                    || row.get("waived").is_some()
            });
        }
    }
    out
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

/// `none` is 0, then the scorecard's levels in order; `skipped` never falls short.
fn rank(levels: &[String], level: &str) -> Option<usize> {
    if level == "none" {
        return Some(0);
    }
    levels.iter().position(|l| l == level).map(|i| i + 1)
}

#[cfg(test)]
fn compare(before: &Value, after: &Value, policy: &NewPolicy) -> Comparison {
    compare_with(before, after, policy, &BTreeSet::new())
}

/// `compare`, where `compact` scorecards' baselines omit passing entities: an entity missing
/// from the baseline that passes now is no change, and one that fails is held to the floor.
fn compare_with(
    before: &Value,
    after: &Value,
    policy: &NewPolicy,
    compact: &BTreeSet<String>,
) -> Comparison {
    let mut c = Comparison::default();
    let empty = Map::new();
    let cards: std::collections::BTreeSet<&String> = before
        .as_object()
        .unwrap_or(&empty)
        .keys()
        .chain(after.as_object().unwrap_or(&empty).keys())
        .collect();
    for card in cards {
        let (b, a) = (obj(&before[card]), obj(&after[card]));
        let is_compact = compact.contains(card.as_str());
        for (id, now) in &a {
            let at = At { card, id };
            // The baseline stores no skipped-only entity: one missing from it is no change.
            if !b.contains_key(id) && skipped_only(now) {
                continue;
            }
            if is_compact && !b.contains_key(id) {
                compact_regressions(&mut c, &at, now);
                continue;
            }
            match b.get(id) {
                // A scorecard new to the baseline baselines everything first (as Betterer's first
                // run does); the floor applies to entities that appear after that.
                None => new_entity(
                    &mut c,
                    &at,
                    now,
                    policy
                        .get(card.as_str())
                        .filter(|_| before.get(card).is_some()),
                ),
                Some(was) => compare_entity(&mut c, &at, was, now),
            }
        }
        for id in b.keys().filter(|id| !a.contains_key(*id)) {
            let at = At { card, id };
            if is_compact {
                // A tool reports only files with findings (SARIF without `artifacts`): gone means
                // its last finding was fixed, or the file was removed.
                c.improvements
                    .push(at.say("no longer reported (fixed, or the file is gone)".into()));
            } else {
                c.other.push(at.say("removed".into()));
            }
        }
    }
    c
}

/// A compact baseline omits clean entities. Each new failure can have its own
/// local hold. Unknown coverage independently prevents confirming the top-level floor.
fn compact_regressions(c: &mut Comparison, at: &At, now: &Value) {
    for rule in obj(&now["failing"]).keys() {
        c.regressions
            .push(at.about(rule, format!("{rule} now fails (it was clean, or is new)")));
    }
    let unknown = strings(&now["unknown"]);
    if !unknown.is_empty() {
        c.regressions.push(at.say(format!(
            "cannot confirm the new or previously clean entity meets the floor: unknown ({})",
            unknown.join(", ")
        )));
    }
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

/// An entity the baseline doesn't have: a regression when it starts below the scorecard's floor.
fn new_entity(c: &mut Comparison, at: &At, now: &Value, floor: Option<&(Vec<String>, String)>) {
    let level = now["level"].as_str().unwrap_or("?");
    let short = floor.and_then(|(levels, min)| {
        let (have, need) = (rank(levels, level)?, rank(levels, min)?);
        (have < need).then_some(min)
    });
    match short {
        Some(min) => c
            .regressions
            .push(at.say(format!("new, at {level}; new entities must reach {min}"))),
        None => c.other.push(at.say(format!("new ({level})"))),
    }
}

/// One entity in both: rules that started failing or whose evidence grew are worse; unknown
/// outcomes on either side are reported but not compared.
fn compare_entity(c: &mut Comparison, at: &At, was: &Value, now: &Value) {
    if now["level"] == "skipped" && was["level"] != "skipped" {
        // Exempted or out of scope: not fixed, so neither better nor worse.
        c.other
            .push(at.say("now skipped (exempt or out of scope)".into()));
        return;
    }
    let (wf, nf) = (obj(&was["failing"]), obj(&now["failing"]));
    let (wu, nu) = (strings(&was["unknown"]), strings(&now["unknown"]));
    for rule in nu.iter().filter(|r| !wu.contains(r)) {
        c.other
            .push(at.say(format!("{rule} unknown now (its data is missing)")));
    }
    for (rule, n) in &nf {
        if wu.contains(rule) {
            c.other
                .push(at.about(rule, format!("{rule} known again: fails")));
        } else if let Some(m) = wf.get(rule) {
            evidence_change(c, at, rule, m, n);
        } else if was["level"] == "skipped" {
            c.other
                .push(at.about(rule, format!("no longer skipped; {rule} fails")));
        } else {
            c.regressions
                .push(at.about(rule, format!("{rule} now fails")));
        }
    }
    for rule in wf
        .keys()
        .filter(|r| !nf.contains_key(*r) && !nu.contains(r))
    {
        c.improvements.push(at.say(format!("{rule} now passes")));
    }
    if was["level"] != now["level"] && wf.keys().eq(nf.keys()) {
        c.other
            .push(at.say(format!("level {} → {}", was["level"], now["level"])));
    }
}

/// A rule failing on both sides: its evidence count may have grown (worse) or shrunk (better).
fn evidence_change(c: &mut Comparison, at: &At, rule: &str, was: &Value, now: &Value) {
    match (was.as_f64(), now.as_f64()) {
        (Some(m), Some(n)) if n > m => c.regressions.push(Change {
            whole_evidence: true,
            ..at.about(rule, format!("{rule} evidence grew {was} → {now}"))
        }),
        (Some(m), Some(n)) if n < m => c
            .improvements
            .push(at.about(rule, format!("{rule} evidence shrank {was} → {now}"))),
        _ => {}
    }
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

/// Markdown inline code that survives backticks in the text: a fence one longer than the longest
/// run inside, padded with spaces when the text starts or ends with a backtick (CommonMark 6.1).
pub(crate) fn inline_code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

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
        sc.name, sc.kind, sc.owner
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

pub(crate) fn md_links(links: &[seikika_model::manifest::Link]) -> String {
    links
        .iter()
        .map(|l| format!("[{}]({})", l.title.replace(['[', ']', '|'], ""), l.url))
        .collect::<Vec<_>>()
        .join(", ")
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

/// A self-contained page built from the same Astro integration used by GitHub Pages.
fn html_page(data_json: &str) -> String {
    let embedded = data_json.replace('<', "\\u003c");
    include_str!("../report-dist/report.html")
        .replace(
            "/*CLIENT*/",
            include_str!("../report-dist/seikika-report.js"),
        )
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
    write(
        "seikika-report.js",
        include_str!("../report-dist/seikika-report.js"),
    )?;
    write("report.json", data_json)?;
    write("index.html", &html_page(data_json))?;
    Ok(())
}

/// `seikika connector records`: one resync of a portal's connector, its records printed as NDJSON.
/// What a tool reported, before any rule reads it; lint records carry the `command` that
/// reproduces them with the tool alone.
pub fn connector_records(portal: &std::path::Path, name: &str) -> ExitCode {
    let run = || -> Result<Vec<Value>, String> {
        let src = seikika_model::load::load(portal).map_err(|e| e.to_string())?;
        let m = crate::portal::manifest_from(&src)?;
        let c = m
            .connectors
            .iter()
            .find(|c| c.name == name)
            .ok_or(format!("no connector {name} in {}", portal.display()))?;
        let program = seikika_api::connectors::binary_for(&c.package);
        let config = seikika_api::connectors::resolve_config(
            &c.name,
            c.config.as_ref().unwrap_or(&Value::Null),
        );
        resync(&c.name, &program, &config, &c.records, None)
    };
    match run() {
        Ok(records) => {
            for r in records {
                println!("{r}");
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
    let src = seikika_model::load::load(path).map_err(|e| EvaluationError::at("manifest", e))?;
    let manifest =
        crate::portal::manifest_from(&src).map_err(|e| EvaluationError::at("manifest", e))?;
    if !fixtures {
        warn_off_pin_tools(&manifest);
    }
    let store = inputs(fixtures, skip, &src.root, &manifest, None)?;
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

/// The ratchet's outcome: for people (`summary`) and for pipelines (`--verdict`, D96).
struct Verdict {
    /// `pass`, `regressed`, `stale`, `missing-baseline`, `unknown` (or `error`, written by `fail`).
    result: &'static str,
    code: u8,
    summary: String,
    written: bool,
    coverage: BTreeMap<String, coverage::Coverage>,
    comparison: Comparison,
    /// Regressions `--accept` recorded (an intended change to those scorecards).
    accepted: Vec<Change>,
    held: Vec<Change>,
    unknown: usize,
    /// Each campaign's recorded starting point (from the baseline, or this run's when new).
    starts: Map<String, Value>,
}

impl Verdict {
    fn new(now: &Value, starts: Map<String, Value>) -> Self {
        Self {
            result: "pass",
            code: 0,
            summary: String::new(),
            written: false,
            coverage: BTreeMap::new(),
            comparison: Comparison::default(),
            accepted: Vec::new(),
            held: Vec::new(),
            unknown: unknown_count(now),
            starts,
        }
    }
}

/// Rules whose `dataFrom` connector is in `--skip`. Their `unknown` is expected: the connector
/// was not run, so the rule has nothing to read. An unknown whose connector ran is not excused.
fn excused_rules(m: &seikika_model::Manifest, skip: &[String]) -> BTreeSet<(String, String)> {
    let skip: BTreeSet<&str> = skip.iter().map(String::as_str).collect();
    let mut out = BTreeSet::new();
    for sc in &m.scorecards {
        for r in &sc.rules {
            if r.data_from.as_deref().is_some_and(|src| skip.contains(src)) {
                out.insert((sc.name.clone(), r.name.clone()));
            }
        }
    }
    out
}

/// Unknown outcomes that `--ci` and `--update` still refuse: the rule names no skipped connector.
fn unexpected_unknowns(m: &seikika_model::Manifest, skip: &[String], now: &Value) -> usize {
    let excused = excused_rules(m, skip);
    let mut n = 0;
    let Some(cards) = now.as_object() else {
        return 0;
    };
    for (card, rows) in cards {
        let Some(rows) = rows.as_object() else {
            continue;
        };
        for row in rows.values() {
            let Some(rules) = row.get("unknown").and_then(Value::as_array) else {
                continue;
            };
            for rule in rules {
                let Some(name) = rule.as_str() else {
                    continue;
                };
                if !excused.contains(&(card.clone(), name.to_string())) {
                    n += 1;
                }
            }
        }
    }
    n
}

/// `--accept` needs `--update` and names scorecards that exist.
fn check_accept(o: &Options, m: &seikika_model::Manifest) -> Result<(), String> {
    if !o.accept.is_empty() && !o.update {
        return Err("--accept records regressions, so it needs --update".into());
    }
    match o
        .accept
        .iter()
        .find(|a| !m.scorecards.iter().any(|sc| &sc.name == *a))
    {
        Some(card) => Err(format!("--accept {card}: no such scorecard")),
        None => Ok(()),
    }
}

/// One line per change, then one per campaign with a recorded start.
fn change_lines(v: &Verdict, m: &seikika_model::Manifest, d: &Derived) -> Vec<String> {
    let c = &v.comparison;
    let mut lines = crate::causes::gate(d, &c.regressions, &crate::judged::judged_rules(m));
    for (mark, changes) in [
        ("held     ", &v.held),
        ("✓ accept ", &v.accepted),
        ("✓ better ", &c.improvements),
        ("· changed", &c.other),
    ] {
        lines.extend(changes.iter().flat_map(|r| r.lines(mark, 0)));
    }
    lines.extend(paydown_lines(&v.starts, d));
    lines
}

type GateHolds = BTreeMap<(String, String, String), Vec<String>>;

/// Only attributed rule regressions are eligible. Floors, unknown coverage and
/// independently evaluated aggregate rules continue to enforce their own gates.
fn apply_holds(v: &mut Verdict, holds: &GateHolds) {
    v.comparison.regressions.retain_mut(|r| {
        if r.rules.is_empty() {
            return true;
        }
        let ids: Option<Vec<_>> = r
            .rules
            .iter()
            .map(|rule| holds.get(&(r.scorecard.clone(), r.entity.clone(), rule.clone())))
            .collect();
        let Some(ids) = ids else {
            return true;
        };
        r.hold_cases = ids.into_iter().flatten().cloned().collect();
        v.held.push(r.clone());
        false
    });
}

/// What the baseline should hold: what is stored now, except that under a local hold its held rows
/// keep their recorded value.
fn expected_results<'a>(before: &Value, stored: &'a Value, held: &[Change]) -> Cow<'a, Value> {
    if held.is_empty() {
        Cow::Borrowed(stored)
    } else {
        Cow::Owned(strict_results(before, stored, held))
    }
}

/// Compare a throwaway projection for strict freshness only. Never persist this view:
/// the actual results, levels, evidence and original baseline remain independently visible.
fn strict_results(before: &Value, stored: &Value, held: &[Change]) -> Value {
    let mut projected = stored.clone();
    for change in held {
        let old = &before[&change.scorecard][&change.entity];
        let current = &mut projected[&change.scorecard][&change.entity];
        let Some(failing) = current["failing"].as_object_mut() else {
            continue;
        };
        for rule in &change.rules {
            match old["failing"].get(rule) {
                Some(v) => {
                    failing.insert(rule.clone(), v.clone());
                }
                None => {
                    failing.remove(rule);
                }
            }
        }
        if failing.is_empty() {
            current.as_object_mut().unwrap().remove("failing");
        }
        if current["failing"] == old["failing"]
            && current["unknown"] == old["unknown"]
            && current["waived"] == old["waived"]
        {
            if old.is_null() {
                projected[&change.scorecard]
                    .as_object_mut()
                    .unwrap()
                    .remove(&change.entity);
            } else {
                current["level"] = old["level"].clone();
            }
        }
    }
    projected
}

/// The verdict against an existing baseline: sets `v.result` and `v.code`, writes the file when
/// `--update` may, and returns the summary's last line.
fn decide(
    o: &Options,
    v: &mut Verdict,
    path: &std::path::Path,
    differs: bool,
    unexpected: usize,
    write: &dyn Fn() -> Result<(), String>,
) -> Result<String, String> {
    let shown = path.display();
    if !v.comparison.regressions.is_empty() {
        (v.result, v.code) = ("regressed", 1);
        return Ok(format!(
            "{} regression(s) against {shown}{}",
            v.comparison.regressions.len(),
            off_pin_note()
        ));
    }
    if unexpected > 0 && (o.ci || o.update || o.fail_on_unknown) {
        // A connector that ran and still produced no data must not be written into the baseline.
        // Unknowns whose `dataFrom` connector was skipped are expected and are recorded.
        (v.result, v.code) = ("unknown", 1);
        let flag = match (o.ci, o.update) {
            (true, _) => "--ci",
            (_, true) => "--update",
            _ => "--fail-on-unknown",
        };
        return Ok(format!(
            "{unexpected} rule outcome(s) unknown and not excused by --skip; {flag} needs those rules evaluated"
        ));
    }
    Ok(match (differs, o.update) {
        (false, _) if v.unknown > 0 => format!(
            "no regressions; {} rule outcome(s) unknown (excused by --skip, or not gating), not compared",
            v.unknown
        ),
        (false, _) => format!("matches {shown}"),
        (true, true) => {
            write()?;
            v.written = true;
            match v.accepted.len() {
                0 => format!("no regressions; updated {shown}"),
                n => format!(
                    "accepted {n} regression(s) in {}; updated {shown}",
                    o.accept.join(", ")
                ),
            }
        }
        (true, false) => {
            (v.result, v.code) = ("stale", u8::from(o.ci));
            let ci = if o.ci { " (--ci)" } else { "" };
            format!(
                "no regressions, but {shown} is out of date{ci}: run with --update and commit it"
            )
        }
    })
}

fn decide_with_holds(
    o: &Options,
    v: &mut Verdict,
    path: &std::path::Path,
    differs: bool,
    unexpected: usize,
    new_held_failure: bool,
    write: &dyn Fn() -> Result<(), String>,
) -> Result<String, String> {
    let mut text = if o.update && (new_held_failure || !v.held.is_empty()) {
        v.result = "baseline-protected";
        v.code = 1;
        "retained the last baseline to avoid recording a new or worsened held failure".into()
    } else {
        decide(o, v, path, differs, unexpected, write)?
    };
    if !v.held.is_empty() {
        use std::fmt::Write as _;
        if !differs && v.code == 0 {
            text = "local gate permits this change".to_owned();
        }
        let _ = write!(text, "; {} regression(s) under a local hold", v.held.len());
    }
    Ok(text)
}

/// Some newly observed failures are changes rather than regressions, for example
/// when previously unknown data becomes available. Holds still protect their baseline.
fn adds_held_failure(before: &Value, now: &Value, holds: &GateHolds) -> bool {
    holds.keys().any(|(card, entity, rule)| {
        now[card][entity]["failing"].get(rule).is_some()
            && before[card][entity]["failing"].get(rule).is_none()
    })
}

fn initialize_baseline(
    o: &Options,
    path: &std::path::Path,
    now: &Value,
    holds: &GateHolds,
    mut v: Verdict,
    write: &dyn Fn() -> Result<(), String>,
) -> Result<Verdict, String> {
    if o.update && adds_held_failure(&Value::Null, now, holds) {
        return Err("a held failure cannot be used to create a baseline".into());
    }
    if o.update {
        write()?;
        v.written = true;
        v.summary = format!("baseline: created {}\n", path.display());
    } else {
        (v.result, v.code) = ("missing-baseline", u8::from(o.ci));
        v.summary = format!(
            "baseline: {} doesn't exist; create it with --update\n",
            path.display()
        );
    }
    Ok(v)
}

/// Compare `now` with the baseline at `path`; write it when `--update` allows.
fn ratchet(
    o: &Options,
    path: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    coverage_blocked: bool,
    holds: &GateHolds,
) -> Result<Verdict, String> {
    check_accept(o, m)?;
    let before = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let restart: &[String] = if o.keep_campaigns { &[] } else { &o.accept };
    let starts = campaign_starts(m, d, before.as_ref().map(|b| &b["campaigns"]), restart);
    let compact = compact_cards(m);
    let stored = compacted(now, &compact);
    let mut doc = json!({"format": FORMAT, "portal": m.portal.name, "results": stored});
    if !starts.is_empty() {
        doc["campaigns"] = Value::Object(starts.clone());
    }
    doc["evidence"] = evidence_keys(d, &advisory(m));
    let write = || {
        std::fs::write(path, seikika_derive::pyjson::pretty(&doc))
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut v = Verdict::new(now, starts);
    let Some(mut b) = before else {
        if coverage_blocked {
            return Ok(v);
        }
        return initialize_baseline(o, path, now, holds, v, &write);
    };
    let had_skipped = b["results"] != without_skipped(&b["results"]);
    b["results"] = without_skipped(&b["results"]);
    v.comparison = compare_with(&b["results"], now, &new_policy(m), &compact);
    mark_known(&mut v.comparison.regressions, &b["evidence"]);
    explain_regressions(&mut v.comparison, &b["results"], now, m, d);
    apply_holds(&mut v, holds);
    if coverage_blocked {
        v.summary = change_lines(&v, m, d).join("\n");
        v.summary.push('\n');
        return Ok(v);
    }
    (v.accepted, v.comparison.regressions) = std::mem::take(&mut v.comparison.regressions)
        .into_iter()
        .partition(|r| o.accept.contains(&r.scorecard));
    let recorded = b["campaigns"].as_object().cloned().unwrap_or_default();
    let target = expected_results(&b["results"], &doc["results"], &v.held);
    let differs = b["results"] != *target || recorded != v.starts;
    let unexpected = unexpected_unknowns(m, &o.skip, now);
    let new_held_failure = o.update && adds_held_failure(&b["results"], now, holds);
    let mut text = decide_with_holds(
        o,
        &mut v,
        path,
        differs,
        unexpected,
        new_held_failure,
        &write,
    )?;
    if v.result == "stale" {
        text.push_str(&stale_detail(&b["results"], &target, recorded != v.starts));
    }
    tidy(
        o,
        &mut v,
        &mut text,
        [b["evidence"] != doc["evidence"], had_skipped],
        &write,
    )?;
    v.summary = format!("{}\nbaseline: {text}\n", change_lines(&v, m, d).join("\n"));
    Ok(v)
}

/// What `--update` would change in a stale baseline, one line per entity (`+` added, `-` gone,
/// `~` changed), so a failing check says what to look at without a second run.
fn stale_detail(before: &Value, after: &Value, campaigns: bool) -> String {
    const SHOWN: usize = 20;
    let empty = Map::new();
    let (b, a) = (
        before.as_object().unwrap_or(&empty),
        after.as_object().unwrap_or(&empty),
    );
    let cards: BTreeSet<&String> = b.keys().chain(a.keys()).collect();
    let mut lines = Vec::new();
    for card in cards {
        let was = b.get(card.as_str()).and_then(Value::as_object);
        let now = a.get(card.as_str()).and_then(Value::as_object);
        let ids: BTreeSet<&String> = was.into_iter().chain(now).flat_map(Map::keys).collect();
        for id in ids {
            let mark = match (was.and_then(|m| m.get(id)), now.and_then(|m| m.get(id))) {
                (None, Some(_)) => '+',
                (Some(_), None) => '-',
                (x, y) if x != y => '~',
                _ => continue,
            };
            lines.push(format!("\n  {mark} {card} · {id}"));
        }
    }
    if campaigns {
        lines.push("\n  ~ campaign starting points".to_owned());
    }
    let more = lines.len().saturating_sub(SHOWN);
    let mut text: String = lines.into_iter().take(SHOWN).collect();
    if more > 0 {
        text.push_str(&format!("\n  and {more} more"));
    }
    text
}

/// Keys explain; they never fail a check. A baseline from before D01M94WTBR0D754M0GZ3H6W3AVV
/// is not stale for its skipped-only entities. `--update` tidies both when nothing else moved:
/// `due` is [evidence keys differ, skipped-only entities stored].
fn tidy(
    o: &Options,
    v: &mut Verdict,
    text: &mut String,
    due: [bool; 2],
    write: &dyn Fn() -> Result<(), String>,
) -> Result<(), String> {
    if !o.update || v.code != 0 || v.written {
        return Ok(());
    }
    let what = [
        "updated its evidence keys",
        "dropped its skipped-only entities",
    ];
    let done: Vec<&str> = what
        .iter()
        .zip(due)
        .filter(|(_, d)| *d)
        .map(|(w, _)| *w)
        .collect();
    if !done.is_empty() {
        write()?;
        v.written = true;
        text.push_str(&format!("; {}", done.join(" and ")));
    }
    Ok(())
}

/// Every regression gets its root cause (crate::causes): evidence, how to reproduce it, and for
/// an aggregate the constituent scorecards that fell and the changes that made them fall.
fn explain_regressions(
    c: &mut Comparison,
    before: &Value,
    now: &Value,
    m: &seikika_model::Manifest,
    d: &Derived,
) {
    let candidates: Vec<Change> = c.regressions.iter().chain(&c.other).cloned().collect();
    crate::causes::explain(&mut c.regressions, &candidates, before, now, m, d);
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

/// The portal's ratchet results at another commit.
fn results_at(o: &Options, rev: &str) -> Result<(Value, Value), String> {
    let (m, d) = live_at(&o.path, o.fixtures, &o.skip, rev)?;
    let advisory = advisory(&m);
    Ok((results(&d, &advisory), evidence_keys(&d, &advisory)))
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
        .map(|(_, m, d)| (m, d));
    let _ = std::env::set_current_dir(&here);
    let _ = git(
        &top,
        &["worktree", "remove", "--force", &tree.to_string_lossy()],
    );
    result
}

/// `--against REV`: what changed since that commit. Regressions exit 1; nothing is written.
fn against(
    o: &Options,
    rev: &str,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    holds: &GateHolds,
) -> Result<Verdict, String> {
    let (before, keys) = results_at(o, rev)?;
    let mut v = Verdict {
        result: "pass",
        code: 0,
        summary: String::new(),
        written: false,
        coverage: BTreeMap::new(),
        comparison: compare_with(&before, now, &new_policy(m), &BTreeSet::new()),
        accepted: Vec::new(),
        held: Vec::new(),
        unknown: unknown_count(now),
        starts: Map::new(),
    };
    mark_known(&mut v.comparison.regressions, &keys);
    explain_regressions(&mut v.comparison, &before, now, m, d);
    apply_holds(&mut v, holds);
    let n = v.comparison.regressions.len();
    if n > 0 {
        (v.result, v.code) = ("regressed", 1);
    }
    let text = match n {
        0 => format!("no regressions against {rev}"),
        n => format!("{n} regression(s) against {rev}"),
    };
    v.summary = format!("{}\nagainst: {text}\n", change_lines(&v, m, d).join("\n"));
    Ok(v)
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
    fn summary_only(&self) -> bool {
        !self.tree
            && self.output.is_none()
            && self.out.is_none()
            && (self.baseline.is_some() || self.against.is_some())
    }
}

fn evaluate_report(o: &Options) -> Result<tree::Evaluation, String> {
    if o.tree {
        if o.output
            .as_deref()
            .is_some_and(|format| !matches!(format, "snapshot" | "html" | "web"))
        {
            return Err("--tree supports -o snapshot, html or web".into());
        }
        return tree::evaluate(o);
    }
    let (root, manifest, inputs) =
        live_inputs(&o.path, o.fixtures, &o.skip).map_err(|e| e.message)?;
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
    })
}

/// Every report source of a portal, each read once now: an offline report has no server to
/// read them again later. A remote git source is cloned under the state directory.
pub(crate) fn read_publications(
    root: &std::path::Path,
    m: &seikika_model::Manifest,
) -> ReportPublications {
    let publications = ReportPublications::load(root, m);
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
    let publications = read_publications(root, m);
    let mut report = component_snapshot(m, d, starts, &publications, children)?;
    report["publication"] =
        seikika_api::report::publication_block(&m.portal.name, None, as_of, &report);
    Ok(report)
}

fn gate_verdict(
    o: &Options,
    root: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    decisions: &LocalDecisions,
) -> Result<Verdict, String> {
    let holds = decisions.holds(m);
    let coverage = coverage::evaluate(root, m, d);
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

fn execute(o: &Options) -> Result<ExitCode, String> {
    if o.output.as_deref() == Some("standard") && !o.tree {
        return standard_only(o);
    }
    let tree::Evaluation {
        root,
        manifest: m,
        derived: d,
        children,
        as_of,
        federated,
    } = evaluate_report(o)?;
    let now = results(&d, &advisory(&m));
    let decisions = LocalDecisions::load(&root, decision_time())
        .map_err(|e| format!("standard decisions: {e}"))?;
    let v = gate_verdict(o, &root, &m, &d, &now, &decisions)?;
    if o.verdict.is_some() {
        save_verdict(o, &verdict_json(o, &v, |_| true));
    }
    let (code, summary) = (ExitCode::from(v.code), &v.summary);
    let output = o
        .output
        .as_deref()
        .unwrap_or(if o.tree { "snapshot" } else { "md" });
    let web = if o.html.is_some() || matches!(output, "web" | "html" | "snapshot") {
        let mut snapshot = offline_snapshot(&root, &m, &d, &v.starts, children, as_of.as_deref())?;
        if let Some(f) = federated {
            snapshot["federated"] = f;
        }
        snapshot.to_string()
    } else {
        String::new()
    };
    if let Some(p) = &o.html {
        std::fs::write(p, html_page(&web)).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    if output == "web" {
        let dir = o
            .out
            .as_ref()
            .ok_or("-o web writes a directory; pass --out DIR")?;
        write_web_parts(dir, &web)?;
        eprint!("{summary}");
        return Ok(code);
    }
    if o.summary_only() {
        print!("{summary}");
        if v.code != 0 {
            println!("every scorecard: add -o md, or --out FILE");
        }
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

    #[cfg(unix)]
    #[test]
    fn a_connector_that_exits_without_completing_fails_the_report() {
        let error = resync("broken", "true", &json!({}), &["repo".into()], None).unwrap_err();
        assert!(error.contains("connector broken: expected connector registration"));
    }

    fn s(v: &[Change]) -> Vec<String> {
        v.iter().map(ToString::to_string).collect()
    }

    fn r(rows: Value) -> Value {
        json!({"card": rows})
    }

    #[test]
    fn inline_code_survives_backticks() {
        assert_eq!(inline_code("plain"), "`plain`");
        assert_eq!(inline_code("run `ruff` alone"), "``run `ruff` alone``");
        assert_eq!(inline_code("`x`"), "`` `x` ``");
    }

    #[test]
    fn ratchet_flags_new_failures_and_growing_evidence() {
        let before =
            r(json!({"a": {"level": "bronze", "failing": {"docs": 3}}, "b": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "bronze", "failing": {"docs": 4}}, "b": {"level": "silver", "failing": {"tests": null}}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert_eq!(
            s(&c.regressions),
            [
                "card · a: docs evidence grew 3 → 4",
                "card · b: tests now fails"
            ]
        );
        // The baseline keeps counts, so a grown list's new item can be anywhere: show it whole.
        assert!(c.regressions[0].whole_evidence && !c.regressions[1].whole_evidence);
        assert!(c.improvements.is_empty());
    }

    #[test]
    fn new_entities_below_the_scorecards_floor_are_regressions() {
        let before = r(json!({"a": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "gold"}, "b": {"level": "none", "failing": {"tested": null}}, "c": {"level": "bronze"}}),
        );
        let policy: NewPolicy = [(
            "card".to_owned(),
            (vec!["bronze".into(), "silver".into()], "bronze".into()),
        )]
        .into();
        let c = compare(&before, &after, &policy);
        assert_eq!(
            s(&c.regressions),
            ["card · b: new, at none; new entities must reach bronze"]
        );
        assert_eq!(s(&c.other), ["card · c: new (bronze)"]);
        assert!(
            compare(&before, &after, &NewPolicy::new())
                .regressions
                .is_empty()
        );
    }

    #[test]
    fn unknown_outcomes_are_neither_worse_nor_better() {
        let before =
            r(json!({"a": {"level": "none", "failing": {"lint": 2}}, "b": {"level": "gold"}}));
        let after = r(
            json!({"a": {"level": "none", "unknown": ["lint"]}, "b": {"level": "none", "unknown": ["lint"]}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert!(
            c.regressions.is_empty() && c.improvements.is_empty(),
            "{:?} {:?}",
            c.regressions,
            c.improvements
        );
        assert_eq!(
            s(&c.other),
            [
                "card · a: lint unknown now (its data is missing)",
                "card · b: lint unknown now (its data is missing)",
                "card · b: level \"gold\" → \"none\""
            ]
        );
        assert_eq!(unknown_count(&after), 2);
        // and back: a rule known again that fails is reported, not counted as a regression
        let c = compare(&after, &before, &NewPolicy::new());
        assert!(c.regressions.is_empty());
        assert_eq!(c.other[0].to_string(), "card · a: lint known again: fails");
    }

    #[test]
    fn compact_scorecards_omit_clean_entities_and_still_catch_regressions() {
        let compact: BTreeSet<String> = ["card".to_owned()].into();
        let policy: NewPolicy =
            [("card".to_owned(), (vec!["clean".into()], "clean".into()))].into();
        let now = r(
            json!({"a": {"level": "none", "failing": {"no-matches": 2}}, "b": {"level": "clean"},
                           "c": {"level": "skipped"}}),
        );
        let stored = compacted(&now, &compact);
        assert_eq!(
            stored,
            r(json!({"a": {"level": "none", "failing": {"no-matches": 2}}}))
        );
        // Against that baseline: a new clean file is no change; a clean file that gains a match,
        // or a new file with one, is a regression; a fixed file is better; an exempted one is neither.
        let after = r(
            json!({"a": {"level": "clean"}, "b": {"level": "none", "failing": {"no-matches": 1}},
                             "d": {"level": "clean"}, "e": {"level": "none", "failing": {"no-matches": 1}}}),
        );
        let c = compare_with(&stored, &after, &policy, &compact);
        assert_eq!(
            s(&c.regressions),
            [
                "card · b: no-matches now fails (it was clean, or is new)",
                "card · e: no-matches now fails (it was clean, or is new)"
            ]
        );
        assert_eq!(s(&c.improvements), ["card · a: no-matches now passes"]);
        assert!(c.other.is_empty(), "{:?}", c.other);
        let skipped = r(json!({"a": {"level": "skipped"}}));
        let c = compare_with(&stored, &skipped, &policy, &compact);
        assert_eq!(
            s(&c.other),
            ["card · a: now skipped (exempt or out of scope)"]
        );
        let gone = r(json!({}));
        let c = compare_with(&stored, &gone, &policy, &compact);
        assert_eq!(
            s(&c.improvements),
            ["card · a: no longer reported (fixed, or the file is gone)"]
        );
    }

    #[test]
    fn a_stale_baseline_lists_what_would_change() {
        let before = r(json!({"a": {"level": "bronze"}, "b": {"level": "silver"}}));
        let after = r(json!({"a": {"level": "silver"}, "c": {"level": "bronze"}}));
        assert_eq!(
            stale_detail(&before, &after, true),
            "\n  ~ card · a\n  - card · b\n  + card · c\n  ~ campaign starting points"
        );
        let many: Map<String, Value> = (0..23)
            .map(|i| (format!("e{i:02}"), json!({"level": "bronze"})))
            .collect();
        let text = stale_detail(&r(json!({})), &json!({"card": many}), false);
        assert_eq!(text.lines().count(), 1 + 20 + 1, "{text}");
        assert!(text.ends_with("\n  and 3 more"), "{text}");
    }

    #[test]
    fn the_baseline_stores_no_skipped_only_entities() {
        // Skipped-only rows are left out of every scorecard's baseline; a skipped row that says
        // more (a waiver) is kept.
        let now = r(json!({"a": {"level": "bronze"}, "b": {"level": "skipped"},
                           "c": {"level": "skipped", "waived": ["tested"]}}));
        let stored = compacted(&now, &BTreeSet::new());
        assert_eq!(
            stored,
            r(json!({"a": {"level": "bronze"},
                     "c": {"level": "skipped", "waived": ["tested"]}}))
        );
        // Against it, the skipped entity is no change; so is a baseline written before, which
        // still holds the row, and normalizes to the same thing.
        assert!(no_change(&compare(&stored, &now, &NewPolicy::new())));
        assert!(no_change(&compare(&now, &now, &NewPolicy::new())));
        assert_eq!(without_skipped(&now), stored);
        // An entity that was scored and is now skipped is still reported, as before.
        let skipped = r(json!({"a": {"level": "skipped"}}));
        let c = compare(&stored, &skipped, &NewPolicy::new());
        assert_eq!(
            s(&c.other),
            [
                "card · a: now skipped (exempt or out of scope)",
                "card · c: removed"
            ]
        );
        // One that stops being skipped is new to the baseline, so the new-entity floor applies.
        let policy: NewPolicy = [(
            "card".to_owned(),
            (vec!["bronze".into(), "silver".into()], "bronze".into()),
        )]
        .into();
        let scored = r(
            json!({"a": {"level": "bronze"}, "b": {"level": "none", "failing": {"tested": 1}},
                              "c": {"level": "skipped", "waived": ["tested"]}}),
        );
        assert_eq!(
            s(&compare(&stored, &scored, &policy).regressions),
            ["card · b: new, at none; new entities must reach bronze"]
        );
    }

    fn no_change(c: &Comparison) -> bool {
        c.regressions.is_empty() && c.improvements.is_empty() && c.other.is_empty()
    }

    #[test]
    fn measures_are_compared_as_numbers() {
        // A rule with a `measure` records it (1070 lines), so one more line is a regression.
        let before = r(json!({"f": {"level": "none", "failing": {"size": 1070}}}));
        let grew = r(json!({"f": {"level": "none", "failing": {"size": 1071}}}));
        let shrank = r(json!({"f": {"level": "none", "failing": {"size": 1069.5}}}));
        let c = compare(&before, &grew, &NewPolicy::new());
        assert_eq!(
            s(&c.regressions),
            ["card · f: size evidence grew 1070 → 1071"]
        );
        let c = compare(&before, &shrank, &NewPolicy::new());
        assert_eq!(
            s(&c.improvements),
            ["card · f: size evidence shrank 1070 → 1069.5"]
        );
        assert_eq!(number(1070.0), json!(1070));
        assert_eq!(number(2.5), json!(2.5));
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
    fn ratchet_records_improvements_and_new_entities() {
        let before = r(json!({"a": {"level": "none", "failing": {"docs": 3, "tests": null}}}));
        let after = r(
            json!({"a": {"level": "none", "failing": {"docs": 1}}, "c": {"level": "none", "failing": {"x": null}}}),
        );
        let c = compare(&before, &after, &NewPolicy::new());
        assert!(c.regressions.is_empty());
        assert_eq!(
            s(&c.improvements),
            [
                "card · a: docs evidence shrank 3 → 1",
                "card · a: tests now passes"
            ]
        );
        assert_eq!(s(&c.other), ["card · c: new (none)"]);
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
