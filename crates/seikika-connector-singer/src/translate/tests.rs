//! L0 golden transcripts and L1 properties of the translator (docs/design/connector-adapters.md
//! §4). Golden cases live in `tests/fixtures/golden/`: `<case>.case.json` (streams, command, kept
//! bookmarks, how the tap ended), `<case>.in.ndjson` (the tap's stdout) and `<case>.out.ndjson`
//! (the protocol messages, without `command_id`, then the outcome). Set `SEIKIKA_BLESS=1` to
//! rewrite the expected output after reviewing a change.

use super::*;
use seikika_connect_core::rng::Rng;
use std::path::{Path, PathBuf};

/// The read time golden cases use for records without `time_extracted`.
const NOW: u64 = 1_800_000_000;

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden")
}

fn stream(kind: &str, key: &[&str], discovered: &[&str]) -> Stream {
    Stream {
        kind: kind.into(),
        key_override: (!key.is_empty()).then(|| key.iter().map(|k| (*k).to_owned()).collect()),
        discovered_key: discovered.iter().map(|k| (*k).to_owned()).collect(),
        replication_key: None,
        forced: None,
    }
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Runs one golden case and returns its output lines.
fn run_case(case: &Value, input: &str) -> Vec<Value> {
    let streams: BTreeMap<String, Stream> = case["streams"]
        .as_object()
        .expect("streams")
        .iter()
        .map(|(name, s)| {
            let kind = s["kind"].as_str().expect("kind");
            (
                name.clone(),
                stream(kind, &strs(&s["key"]), &strs(&s["discoveredKey"])),
            )
        })
        .collect();
    let mode = match (&case["mode"]["resync"], case["mode"]["since"].as_str()) {
        (Value::Array(kinds), _) => Mode::Resync(
            kinds
                .iter()
                .filter_map(|k| k.as_str().map(str::to_owned))
                .collect(),
        ),
        (_, Some(kind)) => Mode::Since(kind.to_owned()),
        _ => panic!("mode must be {{resync: [..]}} or {{since: kind}}"),
    };
    let kept = case["kept"].as_object().cloned().unwrap_or_default();
    let connector = case["connector"].as_str().unwrap_or("shop");
    let mut t = Translator::new(connector, streams, mode, kept);
    let mut out: Vec<Value> = vec![];
    for line in input.split_inclusive('\n') {
        out.extend(t.line(line.as_bytes(), NOW).iter().map(Action::to_message));
    }
    let end = match &case["end"] {
        Value::String(s) if s == "killed" => End::Killed,
        Value::String(s) if s == "signalled" => End::Signalled,
        e if e["exited"].is_i64() => End::Exited(e["exited"].as_i64().unwrap() as i32),
        e if e["refused"].is_string() => End::Refused(e["refused"].as_str().unwrap().into()),
        e => panic!("unknown end {e}"),
    };
    let fin = t.finish(end);
    out.extend(fin.actions.iter().map(Action::to_message));
    out.push(match fin.outcome {
        Outcome::Succeeded => json!({"type": "outcome", "status": "succeeded"}),
        Outcome::Partial => json!({"type": "outcome", "status": "partial"}),
        Outcome::Cancelled => json!({"type": "outcome", "status": "cancelled"}),
        Outcome::Failed(why) => json!({"type": "outcome", "status": "failed", "reason": why}),
    });
    out
}

/// L0: every golden transcript maps exactly as recorded.
#[test]
fn golden_transcripts() {
    let bless = std::env::var_os("SEIKIKA_BLESS").is_some();
    let mut cases: Vec<PathBuf> = std::fs::read_dir(golden_dir())
        .expect("golden dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".case.json"))
        .collect();
    cases.sort();
    assert!(cases.len() >= 10, "golden cases: {cases:?}");
    let mut failures = vec![];
    for case_path in cases {
        let name = case_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".case.json")
            .to_owned();
        let case: Value =
            serde_json::from_str(&std::fs::read_to_string(&case_path).unwrap()).unwrap();
        let input = std::fs::read_to_string(golden_dir().join(format!("{name}.in.ndjson")))
            .unwrap_or_else(|_| panic!("{name}.in.ndjson"));
        let got: String = run_case(&case, &input)
            .iter()
            .map(|m| format!("{m}\n"))
            .collect();
        let out_path = golden_dir().join(format!("{name}.out.ndjson"));
        if bless {
            std::fs::write(&out_path, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&out_path).unwrap_or_default();
        let parse = |s: &str| -> Vec<Value> {
            s.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        };
        if parse(&got) != parse(&want) {
            failures.push(format!("{name}:\n--- want\n{want}--- got\n{got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn resync(kinds: &[&str]) -> Mode {
    Mode::Resync(kinds.iter().map(|k| (*k).to_owned()).collect())
}

fn feed(t: &mut Translator, lines: &[Value]) -> Vec<Action> {
    lines
        .iter()
        .flat_map(|l| t.line(l.to_string().as_bytes(), NOW))
        .collect()
}

fn snapshots(actions: &[Action]) -> Vec<&str> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::SnapshotComplete { kind } => Some(kind.as_str()),
            _ => None,
        })
        .collect()
}

fn cursors(actions: &[Action]) -> Vec<(&str, &str)> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::State { kind, cursor } => Some((kind.as_str(), cursor.as_str())),
            Action::ConnectorState { cursor } => Some(("", cursor.as_str())),
            _ => None,
        })
        .collect()
}

#[test]
fn times_with_offsets_and_fractions_parse() {
    assert_eq!(parse_time("2026-12-05T10:00:00Z"), Some(1_796_464_800));
    assert_eq!(
        parse_time("2026-12-05T10:00:00.123456Z"),
        Some(1_796_464_800)
    );
    assert_eq!(parse_time("2026-12-05T11:30:00+01:30"), Some(1_796_464_800));
    assert_eq!(parse_time("2026-12-05T08:00:00-02:00"), Some(1_796_464_800));
    assert_eq!(parse_time("2026-12-05T10:00:00"), None);
    assert_eq!(parse_time("2026-12-05T10:00:00+0100"), None);
}

/// A stream in the bookmarks the run did not select keeps the kept value: Singer `STATE` is one
/// blob per tap, but the adapter merges it per stream.
#[test]
fn a_partial_state_never_replaces_other_streams_bookmarks() {
    let streams = BTreeMap::from([
        ("a".to_owned(), stream("ka", &["id"], &[])),
        ("b".to_owned(), stream("kb", &["id"], &[])),
    ]);
    let kept = json!({"a": {"pos": 1}, "b": {"pos": 7}, "other": {"x": 1}});
    let mut t = Translator::new(
        "c",
        streams,
        Mode::Since("ka".into()),
        kept.as_object().unwrap().clone(),
    );
    feed(
        &mut t,
        &[json!({"type": "STATE", "value": {"bookmarks": {"a": {"pos": 9}, "b": {"pos": 0}}}})],
    );
    let fin = t.finish(End::Exited(0));
    assert_eq!(
        cursors(&fin.actions),
        vec![
            ("ka", r#"{"pos":9}"#),
            (
                "",
                r#"{"bookmarks":{"a":{"pos":9},"b":{"pos":7},"other":{"x":1}}}"#
            )
        ]
    );
    assert_eq!(fin.kept.unwrap()["b"], json!({"pos": 7}));
}

#[derive(Clone, Copy, Debug)]
enum Fault {
    None,
    NoSchema,
    MissingKey,
}

/// A random transcript over selected streams `a` and `b` and unmapped `u`: each stream's SCHEMA
/// (sometimes left out), records (sometimes keyless), and STATEs whose bookmark for a stream is
/// the line it was written on.
fn transcript(rng: &mut Rng) -> (Vec<Value>, BTreeMap<String, Fault>) {
    let names = ["a", "b", "u"];
    let mut faults = BTreeMap::new();
    let mut lines = vec![];
    for s in names {
        let fault = match rng.below(4) {
            0 => Fault::NoSchema,
            1 => Fault::MissingKey,
            _ => Fault::None,
        };
        faults.insert(s.to_owned(), fault);
        if !matches!(fault, Fault::NoSchema) {
            lines.push(
                json!({"type": "SCHEMA", "stream": s, "schema": {}, "key_properties": ["id"]}),
            );
            lines.push(json!({"type": "ACTIVATE_VERSION", "stream": s, "version": 1}));
        }
    }
    for n in 0..40 {
        let s = names[rng.below(3)];
        if rng.chance(0.3) {
            let at = lines.len();
            let marks: Map<String, Value> = names
                .iter()
                .filter(|_| rng.chance(0.7))
                .map(|s| ((*s).to_owned(), json!({"line": at, "stream": s})))
                .collect();
            lines.push(json!({"type": "STATE", "value": {"bookmarks": marks}}));
        } else {
            let keyless = matches!(faults[s], Fault::MissingKey) && rng.chance(0.2);
            let record = if keyless {
                json!({"v": n})
            } else {
                json!({"id": n, "v": n})
            };
            lines.push(json!({"type": "RECORD", "stream": s, "record": record, "version": 1}));
        }
    }
    (lines, faults)
}

/// The line of a stream's first quarantined record, read off the transcript independently of the
/// translator.
fn first_quarantine(lines: &[Value], stream: &str, schema: bool) -> Option<usize> {
    lines.iter().position(|l| {
        l["type"] == "RECORD" && l["stream"] == stream && (!schema || l["record"]["id"].is_null())
    })
}

/// L1: no stream's cursor moves past its first quarantined record, a cursor is always its own
/// stream's last bookmark before that point, interleaved streams never mix cursors, and the
/// unmapped stream gets none.
#[test]
fn no_cursor_moves_past_a_quarantined_record() {
    let mut rng = Rng::new(7);
    for round in 0..2_000 {
        let (lines, faults) = transcript(&mut rng);
        let streams = BTreeMap::from([
            ("a".to_owned(), stream("ka", &[], &["id"])),
            ("b".to_owned(), stream("kb", &[], &["id"])),
        ]);
        let mut t = Translator::new("c", streams, resync(&["ka", "kb"]), Map::new());
        let mut actions = feed(&mut t, &lines);
        let fin = t.finish(End::Exited(0));
        actions.extend(fin.actions);
        for (s, kind) in [("a", "ka"), ("b", "kb")] {
            let schema = !matches!(faults[s], Fault::NoSchema);
            let stop = first_quarantine(&lines, s, schema).unwrap_or(lines.len());
            let expected = lines[..stop].iter().rev().find_map(|l| {
                (l["type"] == "STATE")
                    .then(|| l["value"]["bookmarks"][s].clone())
                    .filter(|m| !m.is_null())
            });
            let got: Vec<Value> = cursors(&actions)
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, c)| serde_json::from_str(c).unwrap())
                .collect();
            match &expected {
                Some(mark) => assert_eq!(got, vec![mark.clone()], "round {round} stream {s}"),
                None => assert!(got.is_empty(), "round {round} stream {s}: {got:?}"),
            }
            for mark in &got {
                assert_eq!(mark["stream"], s, "round {round}: cursors mix streams");
                assert!(
                    mark["line"].as_u64().unwrap() < stop as u64,
                    "round {round}: past quarantine"
                );
            }
        }
        let connector: Vec<Value> = cursors(&actions)
            .iter()
            .filter(|(k, _)| k.is_empty())
            .map(|(_, c)| serde_json::from_str(c).unwrap())
            .collect();
        for c in connector {
            assert!(
                c["bookmarks"].get("u").is_none(),
                "round {round}: unmapped stream kept"
            );
        }
    }
}

/// An independent statement of §2.4's rule for one stream of a generated run.
struct Model {
    activated: BTreeSet<i64>,
    record_versions: Vec<Option<i64>>,
    quarantined: bool,
    unattributable: bool,
}

/// L1: a snapshot closes exactly when §2.4's rule holds, and no run that failed, was killed or
/// was signalled keeps a cursor or closes a snapshot.
#[test]
fn snapshots_close_only_by_the_rule_and_failed_runs_keep_nothing() {
    let mut rng = Rng::new(42);
    let mut closed = 0;
    for round in 0..3_000 {
        let mut m = Model {
            activated: BTreeSet::new(),
            record_versions: vec![],
            quarantined: false,
            unattributable: false,
        };
        let mut lines: Vec<String> = vec![
            json!({"type": "SCHEMA", "stream": "a", "schema": {}, "key_properties": ["id"]})
                .to_string(),
        ];
        for n in 0..1 + rng.below(12) {
            match rng.below(20) {
                0..=1 => {
                    let v = if rng.chance(0.85) { 1 } else { 2 };
                    m.activated.insert(v);
                    lines.push(
                        json!({"type": "ACTIVATE_VERSION", "stream": "a", "version": v})
                            .to_string(),
                    );
                }
                2 => {
                    m.quarantined = true;
                    lines.push(
                        json!({"type": "RECORD", "stream": "a", "record": {"x": n}, "version": 1})
                            .to_string(),
                    );
                }
                3 if rng.chance(0.3) => {
                    m.unattributable = true;
                    lines.push("{\"type\": \"RECORD\", \"stream\": \"a\"".into());
                }
                4 => lines.push(
                    json!({"type": "STATE", "value": {"bookmarks": {"a": {"n": n}}}}).to_string(),
                ),
                _ => {
                    let v = match rng.below(10) {
                        0 => None,
                        1 => Some(2),
                        _ => Some(1),
                    };
                    m.record_versions.push(v);
                    let mut r = json!({"type": "RECORD", "stream": "a", "record": {"id": n}});
                    if let Some(v) = v {
                        r["version"] = json!(v);
                    }
                    lines.push(r.to_string());
                }
            }
        }
        let end = match rng.below(6) {
            0 => End::Exited(1),
            1 => End::Killed,
            2 => End::Signalled,
            _ => End::Exited(0),
        };
        let clean = end == End::Exited(0);
        let streams = BTreeMap::from([("a".to_owned(), stream("ka", &[], &["id"]))]);
        let mut t = Translator::new("c", streams, resync(&["ka"]), Map::new());
        let mut actions = vec![];
        for l in &lines {
            actions.extend(t.line(l.as_bytes(), NOW));
        }
        let fin = t.finish(end.clone());
        actions.extend(fin.actions);
        let rule = clean
            && !m.quarantined
            && !m.unattributable
            && m.activated.len() == 1
            && m.record_versions
                .iter()
                .all(|v| v.is_some_and(|v| m.activated.contains(&v)));
        assert_eq!(
            snapshots(&actions) == vec!["ka"],
            rule,
            "round {round}: {lines:#?} {end:?}"
        );
        closed += usize::from(rule);
        if !clean || m.unattributable {
            assert!(
                cursors(&actions).is_empty(),
                "round {round}: cursor kept after {end:?}"
            );
        }
    }
    assert!(
        closed > 100,
        "the generator reaches complete snapshots ({closed})"
    );
}

/// L1: any cut of stdout in the middle of a line, or any end other than a clean exit, yields no
/// snapshot and no kept cursor.
#[test]
fn a_truncated_stdout_closes_nothing_and_keeps_nothing() {
    let full: String = [
        json!({"type": "SCHEMA", "stream": "a", "schema": {}, "key_properties": ["id"]}),
        json!({"type": "ACTIVATE_VERSION", "stream": "a", "version": 5}),
        json!({"type": "RECORD", "stream": "a", "record": {"id": 1}, "version": 5}),
        json!({"type": "STATE", "value": {"bookmarks": {"a": {"n": 1}}}}),
        json!({"type": "RECORD", "stream": "a", "record": {"id": 2}, "version": 5}),
        json!({"type": "STATE", "value": {"bookmarks": {"a": {"n": 2}}}}),
    ]
    .iter()
    .map(|l| format!("{l}\n"))
    .collect();
    let boundaries: BTreeSet<usize> = full.match_indices('\n').map(|(i, _)| i + 1).collect();
    for cut in 1..full.len() {
        for end in [End::Exited(0), End::Exited(1), End::Killed, End::Signalled] {
            if (boundaries.contains(&cut) || boundaries.contains(&(cut + 1)))
                && end == End::Exited(0)
            {
                // A cut on a line boundary, or one that drops only the newline, leaves whole
                // messages; with exit 0 it is indistinguishable from a shorter read.
                continue;
            }
            let streams = BTreeMap::from([("a".to_owned(), stream("ka", &[], &["id"]))]);
            let mut t = Translator::new("c", streams, resync(&["ka"]), Map::new());
            let mut actions = vec![];
            for line in full[..cut].split_inclusive('\n') {
                actions.extend(t.line(line.as_bytes(), NOW));
            }
            let fin = t.finish(end.clone());
            actions.extend(fin.actions);
            assert!(snapshots(&actions).is_empty(), "cut {cut} {end:?}");
            assert!(cursors(&actions).is_empty(), "cut {cut} {end:?}");
            assert!(!actions.iter().any(|a| matches!(a, Action::Delete { .. })));
        }
    }
}

#[test]
fn errors_past_the_cap_are_counted_not_dropped() {
    let streams = BTreeMap::from([("a".to_owned(), stream("ka", &[], &["id"]))]);
    let mut t = Translator::new("c", streams, resync(&["ka"]), Map::new());
    let lines: Vec<Value> = (0..60)
        .map(|n| json!({"type": "RECORD", "stream": "a", "record": {"id": n}}))
        .collect();
    let mut actions = feed(&mut t, &lines);
    let fin = t.finish(End::Exited(0));
    assert_eq!(fin.outcome, Outcome::Partial);
    actions.extend(fin.actions);
    let errors: Vec<&Action> = actions
        .iter()
        .filter(|a| matches!(a, Action::Error { .. }))
        .collect();
    assert_eq!(errors.len(), 51);
    assert!(matches!(errors[50], Action::Error { message, .. } if message.starts_with("10 more")));
}
