//! The ratchet gate (docs/design/ratchets.md). With `--baseline FILE` it works in the manner of
//! Betterer's `.betterer.results`: the file records each entity's level and failing rules with
//! their evidence counts. A rule that starts failing, or a failing rule whose evidence grows, is a
//! regression (exit 1). `--update` records improvements; `--ci` also fails when the file is out of
//! date, so the committed file always matches the code. `--against REV` compares with another
//! commit instead and writes nothing.

use super::compare::{
    Change, Comparison, compact_cards, compacted, compare_with, mark_known, new_policy,
    unknown_count, without_skipped,
};
use super::{
    FORMAT, Options, advisory, campaign_starts, coverage, evidence_keys, live_at, off_pin_note,
    paydown_lines, results,
};
use seikika_derive::Derived;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The ratchet's outcome: for people (`summary`) and for pipelines (`--verdict`, D96).
pub(super) struct Verdict {
    /// `pass`, `regressed`, `stale`, `missing-baseline`, `unknown` (or `error`, written by `fail`).
    pub(super) result: &'static str,
    pub(super) code: u8,
    pub(super) summary: String,
    pub(super) written: bool,
    pub(super) coverage: BTreeMap<String, coverage::Coverage>,
    pub(super) comparison: Comparison,
    /// Regressions `--accept` recorded (an intended change to those scorecards).
    pub(super) accepted: Vec<Change>,
    pub(super) held: Vec<Change>,
    pub(super) unknown: usize,
    /// Each campaign's recorded starting point (from the baseline, or this run's when new).
    pub(super) starts: Map<String, Value>,
}

impl Verdict {
    pub(super) fn new(now: &Value, starts: Map<String, Value>) -> Self {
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

/// One line per skipped connector that scorecard rules read (`dataFrom`): how many rule outcomes
/// it leaves unknown, and in which scorecards. A gate skips a connector on purpose; a review that
/// copied the gate's flags should see what it did not check.
fn not_checked(m: &seikika_model::Manifest, skip: &[String], now: &Value) -> String {
    let mut by: BTreeMap<&str, (usize, BTreeSet<&str>)> = BTreeMap::new();
    for sc in &m.scorecards {
        let rows = now.get(&sc.name).and_then(Value::as_object);
        for r in &sc.rules {
            let Some(src) = r
                .data_from
                .as_deref()
                .filter(|s| skip.iter().any(|k| k == s))
            else {
                continue;
            };
            let n = rows.into_iter().flatten().filter(|(_, row)| {
                row["unknown"]
                    .as_array()
                    .is_some_and(|u| u.iter().any(|x| x.as_str() == Some(r.name.as_str())))
            });
            let n = n.count();
            if n > 0 {
                let entry = by.entry(src).or_default();
                entry.0 += n;
                entry.1.insert(sc.name.as_str());
            }
        }
    }
    by.into_iter()
        .map(|(src, (n, cards))| {
            let cards: Vec<&str> = cards.into_iter().collect();
            format!(
                "not checked: --skip {src} leaves {n} rule outcome(s) unknown in {}\n",
                cards.join(", ")
            )
        })
        .collect()
}

/// `--accept` needs `--update` and names scorecards that exist.
fn check_accept(o: &Options, m: &seikika_model::Manifest) -> Result<(), String> {
    if !o.accept.is_empty() && !o.proposes_update() {
        return Err("--accept needs --update or --preview-update".into());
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
        project_finding_keys(old, current, &change.rules);
        if current["failing"] == old["failing"]
            && current["findingKeys"] == old["findingKeys"]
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

fn project_finding_keys(old: &Value, current: &mut Value, rules: &[String]) {
    for rule in rules {
        if let Some(keys) = old["findingKeys"].get(rule) {
            current["findingKeys"][rule] = keys.clone();
        } else if let Some(keys) = current
            .get_mut("findingKeys")
            .and_then(Value::as_object_mut)
        {
            keys.remove(rule);
        }
    }
    if current["findingKeys"]
        .as_object()
        .is_some_and(Map::is_empty)
    {
        current.as_object_mut().unwrap().remove("findingKeys");
    }
}

/// Unexpected unknowns cannot establish a baseline or pass strict CI.
fn block_unknown(o: &Options, v: &mut Verdict, unexpected: usize) -> Option<String> {
    if unexpected == 0 || !(o.ci || o.proposes_update() || o.fail_on_unknown) {
        return None;
    }
    (v.result, v.code) = ("unknown", 1);
    let flag = match (o.ci, o.update, o.preview_update) {
        (true, ..) => "--ci",
        (_, true, _) => "--update",
        (_, _, true) => "--preview-update",
        _ => "--fail-on-unknown",
    };
    Some(format!(
        "{unexpected} rule outcome(s) unknown and not excused by --skip; {flag} needs those rules evaluated"
    ))
}

fn decide(
    o: &Options,
    v: &mut Verdict,
    path: &std::path::Path,
    differs: bool,
    unexpected: usize,
) -> String {
    let shown = path.display();
    if !v.comparison.regressions.is_empty() {
        (v.result, v.code) = ("regressed", 1);
        return format!(
            "{} regression(s) against {shown}{}",
            v.comparison.regressions.len(),
            off_pin_note()
        );
    }
    if let Some(message) = block_unknown(o, v, unexpected) {
        return message;
    }
    match (differs, o.proposes_update()) {
        (false, _) if v.unknown > 0 => format!(
            "no regressions; {} rule outcome(s) unknown (excused by --skip, or not gating), not compared",
            v.unknown
        ),
        (false, _) => format!("matches {shown}"),
        (true, true) => {
            let action = if o.preview_update {
                "would update"
            } else {
                "updated"
            };
            match v.accepted.len() {
                0 => format!("no regressions; {action} {shown}"),
                n => format!(
                    "accepted {n} regression(s) in {}; {action} {shown}",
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
    }
}

fn decide_with_holds(
    o: &Options,
    v: &mut Verdict,
    path: &std::path::Path,
    differs: bool,
    unexpected: usize,
    new_held_failure: bool,
) -> String {
    let mut text = if o.proposes_update() && (new_held_failure || !v.held.is_empty()) {
        v.result = "baseline-protected";
        v.code = 1;
        "retained the last baseline to avoid recording a new or worsened held failure".into()
    } else {
        decide(o, v, path, differs, unexpected)
    };
    if !v.held.is_empty() {
        use std::fmt::Write as _;
        if !differs && v.code == 0 {
            text = "local gate permits this change".to_owned();
        }
        let _ = write!(text, "; {} regression(s) under a local hold", v.held.len());
    }
    text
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
    gate: &Gate<'_>,
    file: &Baseline<'_>,
    mut v: Verdict,
) -> Result<Verdict, String> {
    let o = gate.o;
    let path = file.path.display();
    if !o.proposes_update() {
        (v.result, v.code) = ("missing-baseline", u8::from(o.ci));
        v.summary = format!("baseline: {path} doesn't exist; create it with --update\n");
    } else if adds_held_failure(&Value::Null, gate.now, gate.holds) {
        return Err("a held failure cannot be used to create a baseline".into());
    } else if let Some(message) = block_unknown(o, &mut v, gate.unexpected()) {
        v.summary = format!("baseline: {message}\n");
    } else {
        let action = if o.preview_update {
            "would create"
        } else {
            "created"
        };
        v.summary = format!("baseline: {action} {path}\n");
        file.apply(o, &mut v)?;
    }
    Ok(v)
}

/// The fixed inputs of one gate run.
struct Gate<'a> {
    o: &'a Options,
    m: &'a seikika_model::Manifest,
    d: &'a Derived,
    now: &'a Value,
    holds: &'a GateHolds,
}

/// The baseline file, and the document `--update` would write to it.
struct Baseline<'a> {
    path: &'a std::path::Path,
    before: &'a str,
    doc: Value,
}

impl Baseline<'_> {
    fn apply(&self, o: &Options, verdict: &mut Verdict) -> Result<(), String> {
        let after = seikika_derive::pyjson::pretty(&self.doc);
        if o.preview_update {
            let diff = super::baseline_diff::diff(self.before, &after)
                .map_err(|error| format!("baseline preview: {error}"))?;
            verdict.summary.push_str(&diff);
        } else {
            std::fs::write(self.path, after)
                .map_err(|e| format!("{}: {e}", self.path.display()))?;
            verdict.written = true;
        }
        Ok(())
    }
}

fn load_baseline(path: &std::path::Path) -> Result<Option<(String, Value)>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read baseline {}: {e}", path.display())),
    };
    let doc: Value = serde_json::from_str(&text)
        .map_err(|e| format!("invalid baseline {}: {e}", path.display()))?;
    if doc["format"] != FORMAT || !doc["results"].is_object() {
        return Err(format!(
            "invalid baseline {}: expected {FORMAT} results",
            path.display()
        ));
    }
    Ok(Some((text, doc)))
}

impl Gate<'_> {
    fn unexpected(&self) -> usize {
        unexpected_unknowns(self.m, &self.o.skip, self.now)
    }

    /// The document `--update` writes, each campaign's starting point, and the compact scorecards.
    fn baseline_doc(
        &self,
        before: Option<&Value>,
    ) -> (Value, Map<String, Value>, BTreeSet<String>) {
        let (o, m) = (self.o, self.m);
        let restart: &[String] = if o.keep_campaigns { &[] } else { &o.accept };
        let starts = campaign_starts(m, self.d, before.map(|b| &b["campaigns"]), restart);
        let compact = compact_cards(m);
        let stored = compacted(self.now, &compact);
        let mut doc = json!({"format": FORMAT, "portal": m.portal.name, "results": stored});
        if !starts.is_empty() {
            doc["campaigns"] = Value::Object(starts.clone());
        }
        doc["evidence"] = evidence_keys(self.d, &advisory(m));
        (doc, starts, compact)
    }

    /// What changed since `before`: compared, known evidence marked, regressions explained and
    /// local holds applied. The baseline and `--against` share this step.
    fn changes(&self, v: &mut Verdict, before: &Value, keys: &Value, compact: &BTreeSet<String>) {
        v.comparison = compare_with(before, self.now, &new_policy(self.m), compact);
        mark_known(&mut v.comparison.regressions, keys);
        explain_regressions(&mut v.comparison, before, self.now, self.m, self.d);
        apply_holds(v, self.holds);
    }

    /// The verdict against the existing baseline `b`, whose skipped-only rows are already gone:
    /// whether it is stale, the decision (writing `file` when `--update` may), the stale detail
    /// and the tidy-up. Returns the summary's baseline line.
    fn settle(
        &self,
        v: &mut Verdict,
        b: &Value,
        file: &Baseline,
        had_skipped: bool,
    ) -> (String, bool) {
        let (o, now) = (self.o, self.now);
        let recorded = b["campaigns"].as_object().cloned().unwrap_or_default();
        let target = expected_results(&b["results"], &file.doc["results"], &v.held);
        let differs = b["results"] != *target || recorded != v.starts;
        let new_held_failure =
            o.proposes_update() && adds_held_failure(&b["results"], now, self.holds);
        let mut text = decide_with_holds(
            o,
            v,
            file.path,
            differs,
            self.unexpected(),
            new_held_failure,
        );
        if v.result == "stale" {
            text.push_str(&stale_detail(&b["results"], &target, recorded != v.starts));
        }
        if !o.proposes_update() || v.code != 0 {
            return (text, false);
        }
        let due = [b["evidence"] != file.doc["evidence"], had_skipped];
        let update = differs || tidy(o, &mut text, due);
        (text, update)
    }
}

/// Compare `now` with the baseline at `path`; write it when `--update` allows.
pub(super) fn ratchet(
    o: &Options,
    path: &std::path::Path,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    coverage_blocked: bool,
    holds: &GateHolds,
) -> Result<Verdict, String> {
    check_accept(o, m)?;
    let gate = Gate {
        o,
        m,
        d,
        now,
        holds,
    };
    let (baseline_text, before) = match load_baseline(path)? {
        Some((text, doc)) => (text, Some(doc)),
        None => (String::new(), None),
    };
    let (doc, starts, compact) = gate.baseline_doc(before.as_ref());
    let file = Baseline {
        path,
        before: &baseline_text,
        doc,
    };
    let mut v = Verdict::new(now, starts);
    let Some(mut b) = before else {
        if coverage_blocked {
            return Ok(v);
        }
        return initialize_baseline(&gate, &file, v);
    };
    let had_skipped = b["results"] != without_skipped(&b["results"]);
    b["results"] = without_skipped(&b["results"]);
    gate.changes(&mut v, &b["results"], &b["evidence"], &compact);
    if coverage_blocked {
        v.summary = change_lines(&v, m, d).join("\n");
        v.summary.push('\n');
        return Ok(v);
    }
    (v.accepted, v.comparison.regressions) = std::mem::take(&mut v.comparison.regressions)
        .into_iter()
        .partition(|r| o.accept.contains(&r.scorecard));
    let (text, update) = gate.settle(&mut v, &b, &file, had_skipped);
    v.summary = format!(
        "{}\nbaseline: {text}\n{}",
        change_lines(&v, m, d).join("\n"),
        not_checked(m, &o.skip, now)
    );
    if update {
        file.apply(o, &mut v)?;
    }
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
fn tidy(o: &Options, text: &mut String, due: [bool; 2]) -> bool {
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
    if done.is_empty() {
        return false;
    }
    if o.preview_update {
        text.push_str("; would tidy the baseline");
    } else {
        text.push_str(&format!("; {}", done.join(" and ")));
    }
    true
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

/// The portal's ratchet results at another commit.
fn results_at(o: &Options, rev: &str) -> Result<(Value, Value), String> {
    let (m, d) = live_at(&o.path, o.fixtures, &o.skip, rev)?;
    let advisory = advisory(&m);
    Ok((results(&m, &d, &advisory)?, evidence_keys(&d, &advisory)))
}

/// `--against REV`: what changed since that commit. Regressions exit 1; nothing is written.
pub(super) fn against(
    o: &Options,
    rev: &str,
    m: &seikika_model::Manifest,
    d: &Derived,
    now: &Value,
    holds: &GateHolds,
) -> Result<Verdict, String> {
    let (before, keys) = results_at(o, rev)?;
    let mut v = Verdict::new(now, Map::new());
    let gate = Gate {
        o,
        m,
        d,
        now,
        holds,
    };
    gate.changes(&mut v, &before, &keys, &BTreeSet::new());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_each_skipped_connector_and_what_it_leaves_unknown() {
        let m: seikika_model::Manifest = serde_norway::from_str(
            "apiVersion: seikika.com/v1\nportal: {name: t, owner: group:t, seikika: \">=0.1\"}\nscorecards:\n  - name: ci\n    kind: Workflow\n    owner: group:t\n    levels: [bronze]\n    rules:\n      - {name: green, level: bronze, check: 'true', dataFrom: runs}\n      - {name: lint, level: bronze, check: 'true'}\n",
        )
        .unwrap();
        let now = json!({"ci": {
            "workflow:a": {"level": "bronze", "unknown": ["green"]},
            "workflow:b": {"level": "bronze", "unknown": ["green", "lint"]},
            "workflow:c": {"level": "bronze"}
        }});
        assert_eq!(
            not_checked(&m, &["runs".to_owned()], &now),
            "not checked: --skip runs leaves 2 rule outcome(s) unknown in ci\n"
        );
        // A skipped connector no rule reads, or nothing skipped, adds nothing.
        assert_eq!(not_checked(&m, &["other".to_owned()], &now), "");
        assert_eq!(not_checked(&m, &[], &now), "");
    }

    fn r(rows: Value) -> Value {
        json!({"card": rows})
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
}
