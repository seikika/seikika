//! Singer messages → Seikika connector messages, with no I/O (docs/design/connector-adapters.md
//! §2.4, §3.3). The driver feeds it the tap's stdout one line at a time with the read time, then
//! how the tap ended, and writes the [`Action`]s it returns.
//!
//! The rules it keeps:
//!
//! - A `RECORD` becomes a record whose id is `<connector>:<stream>/<key>…` ([`crate::id`]); one
//!   with `_sdc_deleted_at` set becomes a delete. A `RECORD` before its stream's `SCHEMA`, or
//!   missing a key property, is quarantined: reported as an `invalid_message` error, never sent.
//! - A stream's snapshot closes only in a resync, when the tap sent `ACTIVATE_VERSION v` for it,
//!   every record of it carried version `v`, none was quarantined, nothing unattributable went
//!   wrong, the adapter sent no signal and the tap exited 0.
//! - `STATE` is one blob per tap. Its `bookmarks` are kept per stream, and only once the tap
//!   exits 0 unsignalled: each read kind gets its stream's bookmark as its cursor, and the
//!   connector-wide state is the kept bookmarks with the read streams' replaced. A stream's
//!   bookmark stops moving at its first quarantined record; a line that cannot be attributed to a
//!   stream (malformed JSON, an unknown message type) drops every cursor of the run.
//! - Messages of streams the configuration does not map, or the command did not select, are
//!   ignored, with one log line per stream.
//! - `BATCH` and unknown message types are errors, never dropped silently.

use crate::config::Stream;
use crate::id;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Errors reported one by one before the rest are counted in a single summary.
const MAX_ERRORS: u64 = 50;

/// What the command asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    /// A full read of these kinds.
    Resync(BTreeSet<String>),
    /// An incremental read of one kind from its kept cursor.
    Since(String),
}

/// One thing to write for the command.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Record {
        kind: String,
        external_id: String,
        data: Value,
        observed_at: u64,
    },
    Delete {
        kind: String,
        external_id: String,
    },
    Error {
        code: &'static str,
        message: String,
    },
    Log {
        level: &'static str,
        message: String,
    },
    SnapshotComplete {
        kind: String,
    },
    /// The cursor for `refresh … since` of `kind`: its stream's bookmark as canonical JSON.
    State {
        kind: String,
        cursor: String,
    },
    /// The connector-wide cursor: `{"bookmarks": {…}}` as canonical JSON.
    ConnectorState {
        cursor: String,
    },
}

impl Action {
    /// The protocol message this action writes, without `command_id`: the golden transcripts'
    /// format.
    #[cfg(test)]
    pub fn to_message(&self) -> Value {
        match self {
            Action::Record {
                kind,
                external_id,
                data,
                observed_at,
            } => json!({"type": "record", "kind": kind, "externalId": external_id, "data": data,
                        "observed_at": seikika_connect_core::time::rfc3339(*observed_at)}),
            Action::Delete { kind, external_id } => {
                json!({"type": "delete", "kind": kind, "externalId": external_id})
            }
            Action::Error { code, message } => {
                json!({"type": "error", "code": code, "message": message})
            }
            Action::Log { level, message } => {
                json!({"type": "log", "level": level, "message": message})
            }
            Action::SnapshotComplete { kind } => json!({"type": "snapshot_complete", "kind": kind}),
            Action::State { kind, cursor } => {
                json!({"type": "state", "kind": kind, "cursor": cursor})
            }
            Action::ConnectorState { cursor } => json!({"type": "state", "cursor": cursor}),
        }
    }
}

/// How the tap's run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    /// It exited by itself with this status.
    Exited(i32),
    /// A signal the adapter did not send ended it.
    Killed,
    /// The adapter signalled it, for a cancel or a deadline, whatever it did next. The SDK drops
    /// a cancelled handler before the tap ends, so the driver never gets here and nothing more is
    /// written; the variant states the rule where the other ends are tested.
    #[cfg_attr(not(test), expect(dead_code))]
    Signalled,
    /// The adapter refuses the run, such as one whose tap rewrote its config.
    Refused(String),
}

/// The command's outcome.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Succeeded,
    /// Exit 0 with errors: something was quarantined or not understood.
    Partial,
    Failed(String),
    Cancelled,
}

/// What [`Translator::finish`] returns.
#[derive(Debug)]
pub struct Finish {
    pub actions: Vec<Action>,
    pub outcome: Outcome,
    /// The bookmarks to keep for the next run, when the run kept any.
    pub kept: Option<Map<String, Value>>,
}

/// What one stream did in this run.
#[derive(Debug, Default)]
struct StreamRun {
    schema_key: Option<Vec<String>>,
    schema_seen: bool,
    /// Versions named by `ACTIVATE_VERSION`, as canonical JSON.
    activated: BTreeSet<String>,
    /// Versions carried by records, as canonical JSON.
    versions: BTreeSet<String>,
    /// A record carried no version.
    unversioned: bool,
    /// A record of this stream was quarantined or lost: its bookmark stops and its snapshot
    /// cannot close.
    tainted: bool,
}

/// Translates one run of a tap.
pub struct Translator {
    connector: String,
    streams: BTreeMap<String, Stream>,
    mode: Mode,
    /// The streams this command reads.
    selected: BTreeSet<String>,
    kept: Map<String, Value>,
    runs: BTreeMap<String, StreamRun>,
    /// The last bookmark of each selected stream before anything tainted it.
    pending: BTreeMap<String, Value>,
    /// Something no stream can be blamed for went wrong: no cursor and no snapshot.
    tainted_all: bool,
    ignored: BTreeSet<String>,
    opaque_state_logged: bool,
    errors: u64,
    line: u64,
}

impl Translator {
    /// A translator for one run of `mode` over the configured `streams`, with the bookmarks kept
    /// from earlier runs.
    pub fn new(
        connector: &str,
        streams: BTreeMap<String, Stream>,
        mode: Mode,
        kept: Map<String, Value>,
    ) -> Self {
        let selected = streams
            .iter()
            .filter(|(_, s)| match &mode {
                Mode::Resync(kinds) => kinds.contains(&s.kind),
                Mode::Since(kind) => &s.kind == kind,
            })
            .map(|(name, _)| name.clone())
            .collect();
        Self {
            connector: connector.to_owned(),
            streams,
            mode,
            selected,
            kept,
            runs: BTreeMap::new(),
            pending: BTreeMap::new(),
            tainted_all: false,
            ignored: BTreeSet::new(),
            opaque_state_logged: false,
            errors: 0,
            line: 0,
        }
    }

    /// The streams this run selects.
    pub fn selected(&self) -> &BTreeSet<String> {
        &self.selected
    }

    fn error(&mut self, code: &'static str, message: String) -> Vec<Action> {
        self.errors += 1;
        if self.errors > MAX_ERRORS {
            return vec![];
        }
        vec![Action::Error { code, message }]
    }

    /// Something went wrong that no stream can be blamed for.
    fn taint_all(&mut self, code: &'static str, message: String) -> Vec<Action> {
        self.tainted_all = true;
        self.pending.clear();
        self.error(code, message)
    }

    fn quarantine(&mut self, stream: &str, message: String) -> Vec<Action> {
        self.runs.entry(stream.to_owned()).or_default().tainted = true;
        self.error(
            "invalid_message",
            format!(
                "line {}: stream `{stream}`: {message}; the record was quarantined",
                self.line
            ),
        )
    }

    /// `Some(stream)` when this run reads `stream`; otherwise logs once that it is ignored.
    fn read_stream(&mut self, stream: &str, out: &mut Vec<Action>) -> bool {
        if self.selected.contains(stream) {
            return true;
        }
        if self.ignored.insert(stream.to_owned()) {
            let why = if self.streams.contains_key(stream) {
                "not selected by this command"
            } else {
                "not mapped to a kind in `streams`"
            };
            out.push(Action::Log {
                level: "info",
                message: format!("ignoring stream `{stream}`: {why}"),
            });
        }
        false
    }

    /// An oversized or unreadable line: the adapter cannot tell which stream lost data.
    pub fn unreadable(&mut self, why: &str) -> Vec<Action> {
        self.line += 1;
        self.taint_all("invalid_message", format!("line {}: {why}", self.line))
    }

    /// Translates one line of the tap's stdout, read at `now` (Unix seconds).
    pub fn line(&mut self, raw: &[u8], now: u64) -> Vec<Action> {
        self.line += 1;
        if raw.iter().all(u8::is_ascii_whitespace) {
            return vec![];
        }
        let msg: Value = match serde_json::from_slice(raw) {
            Ok(Value::Object(m)) => Value::Object(m),
            Ok(_) => {
                return self.taint_all(
                    "invalid_message",
                    format!("line {}: not a JSON object", self.line),
                );
            }
            Err(e) => {
                return self.taint_all(
                    "invalid_message",
                    format!("line {}: not JSON ({e})", self.line),
                );
            }
        };
        let ty = msg["type"].as_str().unwrap_or_default().to_owned();
        let stream = msg["stream"].as_str().map(str::to_owned);
        match (ty.as_str(), stream) {
            ("RECORD", Some(s)) => self.record(&s, &msg, now),
            ("SCHEMA", Some(s)) => {
                let mut out = vec![];
                if self.read_stream(&s, &mut out) {
                    let run = self.runs.entry(s).or_default();
                    run.schema_seen = true;
                    let key = strings(&msg["key_properties"]);
                    run.schema_key = (!key.is_empty()).then_some(key);
                }
                out
            }
            ("ACTIVATE_VERSION", Some(s)) => {
                let mut out = vec![];
                if self.read_stream(&s, &mut out) {
                    // A version that names nothing cannot prove the snapshot complete.
                    if msg["version"].is_null() {
                        self.runs.entry(s.clone()).or_default().tainted = true;
                        out.extend(self.error(
                            "invalid_message",
                            format!(
                                "line {}: stream `{s}`: ACTIVATE_VERSION without a version; the snapshot stays open",
                                self.line
                            ),
                        ));
                    } else {
                        let version = id::canonical(&msg["version"]);
                        self.runs.entry(s).or_default().activated.insert(version);
                    }
                }
                out
            }
            ("STATE", _) => self.state(&msg["value"]),
            ("BATCH", Some(s)) => {
                let mut out = vec![];
                if self.read_stream(&s, &mut out) {
                    self.runs.entry(s.clone()).or_default().tainted = true;
                    out.extend(self.error(
                        "unsupported_message",
                        format!(
                            "line {}: stream `{s}`: BATCH messages are not supported; its records were not read",
                            self.line
                        ),
                    ));
                }
                out
            }
            ("RECORD" | "SCHEMA" | "ACTIVATE_VERSION" | "BATCH", None) => self.taint_all(
                "invalid_message",
                format!("line {}: a {ty} message without a `stream`", self.line),
            ),
            (other, Some(s)) if self.selected.contains(&s) => {
                self.runs.entry(s.clone()).or_default().tainted = true;
                self.error(
                    "unsupported_message",
                    format!(
                        "line {}: stream `{s}`: unknown message type `{other}`",
                        self.line
                    ),
                )
            }
            (other, _) => self.taint_all(
                "unsupported_message",
                format!("line {}: unknown message type `{other}`", self.line),
            ),
        }
    }

    fn record(&mut self, stream: &str, msg: &Value, now: u64) -> Vec<Action> {
        let mut out = vec![];
        if !self.read_stream(stream, &mut out) {
            return out;
        }
        let run = self.runs.entry(stream.to_owned()).or_default();
        if !run.schema_seen {
            return self.quarantine(stream, "RECORD before its SCHEMA".into());
        }
        match msg.get("version") {
            Some(v) if !v.is_null() => {
                run.versions.insert(id::canonical(v));
            }
            _ => run.unversioned = true,
        }
        let config = &self.streams[stream];
        let key = config
            .key_override
            .clone()
            .or_else(|| run.schema_key.clone())
            .unwrap_or_else(|| config.discovered_key.clone());
        let kind = config.kind.clone();
        let Some(data) = msg["record"].as_object() else {
            return self.quarantine(stream, "`record` is not an object".into());
        };
        if key.is_empty() {
            return self.quarantine(stream, "no key properties".into());
        }
        let mut values = Vec::with_capacity(key.len());
        for k in &key {
            match data.get(k) {
                Some(v) if !v.is_null() && !id::exact(v) => {
                    return self.quarantine(
                        stream,
                        format!("key property `{k}` is a number too large to identify exactly"),
                    );
                }
                Some(v) if !v.is_null() => values.push(v),
                _ => return self.quarantine(stream, format!("missing key property `{k}`")),
            }
        }
        let external_id = id::encode(&self.connector, stream, &values);
        if data.get("_sdc_deleted_at").is_some_and(|v| !v.is_null()) {
            out.push(Action::Delete { kind, external_id });
            return out;
        }
        let observed_at = msg["time_extracted"]
            .as_str()
            .and_then(parse_time)
            .unwrap_or(now);
        out.push(Action::Record {
            kind,
            external_id,
            data: Value::Object(data.clone()),
            observed_at,
        });
        out
    }

    fn state(&mut self, value: &Value) -> Vec<Action> {
        let Some(bookmarks) = value["bookmarks"].as_object() else {
            if self.opaque_state_logged {
                return vec![];
            }
            self.opaque_state_logged = true;
            return vec![Action::Log {
                level: "warn",
                message: "a STATE without a `bookmarks` object cannot be kept per stream; this run keeps no cursor from it".into(),
            }];
        };
        if self.tainted_all {
            return vec![];
        }
        for (stream, mark) in bookmarks {
            let tainted = self.runs.get(stream).is_some_and(|r| r.tainted);
            if self.selected.contains(stream) && !tainted {
                self.pending.insert(stream.clone(), mark.clone());
            }
        }
        vec![]
    }

    /// Whether `stream`'s full read is proven (§2.4), given that the tap exited 0 unsignalled.
    fn snapshot_done(&self, stream: &str) -> bool {
        let Some(run) = self.runs.get(stream) else {
            return false;
        };
        !self.tainted_all
            && !run.tainted
            && !run.unversioned
            && run.activated.len() == 1
            && run.versions.is_subset(&run.activated)
    }

    /// Ends the run. Only a tap that exited 0 without a signal from the adapter closes snapshots
    /// or keeps cursors.
    pub fn finish(mut self, end: End) -> Finish {
        let failed = |why: String| Finish {
            actions: vec![],
            outcome: Outcome::Failed(why),
            kept: None,
        };
        match end {
            End::Signalled => {
                return Finish {
                    actions: vec![],
                    outcome: Outcome::Cancelled,
                    kept: None,
                };
            }
            End::Killed => return failed("the tap was killed by a signal".into()),
            End::Exited(code) if code != 0 => {
                return failed(format!("the tap exited with status {code}"));
            }
            End::Refused(why) => return failed(why),
            End::Exited(_) => {}
        }
        let mut actions = vec![];
        if self.errors > MAX_ERRORS {
            actions.push(Action::Error {
                code: "invalid_message",
                message: format!("{} more errors were not reported", self.errors - MAX_ERRORS),
            });
        }
        if matches!(self.mode, Mode::Resync(_)) {
            for stream in &self.selected {
                if self.snapshot_done(stream) {
                    actions.push(Action::SnapshotComplete {
                        kind: self.streams[stream].kind.clone(),
                    });
                }
            }
        }
        let mut kept = None;
        if !self.pending.is_empty() {
            for (stream, mark) in &self.pending {
                actions.push(Action::State {
                    kind: self.streams[stream].kind.clone(),
                    cursor: id::canonical(mark),
                });
            }
            let mut merged = std::mem::take(&mut self.kept);
            merged.extend(std::mem::take(&mut self.pending));
            actions.push(Action::ConnectorState {
                cursor: id::canonical(&json!({"bookmarks": merged})),
            });
            kept = Some(merged);
        }
        Finish {
            actions,
            outcome: if self.errors > 0 {
                Outcome::Partial
            } else {
                Outcome::Succeeded
            },
            kept,
        }
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// Unix seconds of an RFC 3339 time such as `2026-12-05T10:00:00.123+01:00`.
pub fn parse_time(s: &str) -> Option<u64> {
    let base = seikika_connect_core::time::parse_rfc3339(s)?;
    let rest = s.get(19..)?;
    let rest = rest
        .strip_prefix('.')
        .map_or(rest, |r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
    let offset = match rest {
        "Z" | "z" => 0i64,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let hh: i64 = rest.get(1..3)?.parse().ok()?;
            let mm: i64 = rest.get(4..6)?.parse().ok()?;
            if rest.len() != 6 || rest.as_bytes()[3] != b':' {
                return None;
            }
            sign * (hh * 3600 + mm * 60)
        }
    };
    u64::try_from(i64::try_from(base).ok()? - offset).ok()
}

#[cfg(test)]
mod tests;
