//! One event per SQL invocation. Keep all labels bounded. Never record query
//! text, paths, error messages, resource keys, endpoint names or rows.
use super::{Options, Result, live::Reads};
use serde_json::json;
use std::{collections::BTreeMap, process::ExitCode, time::Instant};

pub(super) struct Event {
    pub start: Instant,
    engine: super::options::Engine,
    mode: &'static str,
    phase: &'static str,
    since: Instant,
    timings: BTreeMap<&'static str, u128>,
    pub reads: Option<Reads>,
    pub queries: usize,
    pub tables: usize,
    pub input_rows: usize,
    pub output_rows: usize,
    pub hits: usize,
    pub errors: usize,
    decisions: Option<serde_json::Value>,
}

impl Event {
    pub(super) fn new(o: &Options) -> Self {
        let start = Instant::now();
        let mode = if o.engines {
            "engines"
        } else if o.tables {
            "tables"
        } else if o.explain {
            "explain"
        } else if o.checks.is_some() {
            "checks"
        } else if o.batch.is_some() {
            "batch"
        } else if o.replay.is_some() {
            "replay"
        } else if o.migrate.is_some() {
            "migrate"
        } else if o.from.is_some() {
            "offline"
        } else if o.preview_action.is_some() {
            "preview"
        } else if o.standard.is_some() {
            "standard"
        } else {
            "query"
        };
        Self {
            engine: o.engine,
            start,
            mode,
            phase: "input",
            since: start,
            timings: BTreeMap::new(),
            reads: None,
            queries: 0,
            tables: 0,
            input_rows: 0,
            output_rows: 0,
            hits: 0,
            errors: 0,
            decisions: None,
        }
    }

    pub(super) fn stage(&mut self, next: &'static str) {
        let now = Instant::now();
        self.timings
            .insert(self.phase, (now - self.since).as_micros());
        self.phase = next;
        self.since = now;
    }

    pub(super) fn decisions(
        &mut self,
        rows: &[serde_json::Value],
        incomplete: bool,
        offline: bool,
    ) {
        let count = |outcome: &str| rows.iter().filter(|r| r["outcome"] == outcome).count();
        self.decisions = Some(json!({
            "pass":count("pass"), "fail":count("fail"), "unknown":count("unknown"),
            "missing":rows.iter().filter(|r| r["missing"] == true).count(),
            "incomplete":incomplete, "offline":offline
        }));
    }

    pub(super) fn emit(&mut self, result: &Result<ExitCode>) {
        let last = self.phase;
        self.stage("done");
        let status = match result {
            Err(_) => "error",
            Ok(c) if *c == ExitCode::SUCCESS => "ok",
            Ok(_) => "failed",
        };
        eprintln!(
            "{}",
            json!({"event":"seikika.sql.v1","mode":self.mode,"engine":self.engine,"status":status,
            "decisions":self.decisions,"last_stage":last,"elapsed_us":self.start.elapsed().as_micros(),"stages_us":self.timings,
            "queries":self.queries,"tables":self.tables,"input_rows":self.input_rows,"output_rows":self.output_rows,
            "cache_hits":self.hits,"observation_errors":self.errors,
            "http_reads":self.reads.as_ref().map_or(0,Reads::count),"http_bytes":self.reads.as_ref().map_or(0,Reads::received)})
        );
    }
}
