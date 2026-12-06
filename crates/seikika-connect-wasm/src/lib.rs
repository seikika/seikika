//! The connector sandbox's engine: `seikika-connect-core` compiled to `wasm32-unknown-unknown`
//! with a four-function ABI and one import, `env.seikika_random(ptr, len)` (getrandom's `custom`
//! backend, selected for this target in `.cargo/config.toml`).
//!
//! Every request is one JSON object with an `op`, and every answer is JSON. The docs site's
//! workbench, fault lab and guided tour run on it; `npm/site/src/lib/connectors/engine.ts` is the
//! only caller.
//!
//! ```js
//! const { instance } = await WebAssembly.instantiate(bytes, { env: { seikika_random } });
//! const { memory, seikika_alloc, seikika_free, seikika_call } = instance.exports;
//! const input = new TextEncoder().encode(JSON.stringify({ op: "sim.run", profile, seed: 1 }));
//! const ptr = seikika_alloc(input.length);
//! new Uint8Array(memory.buffer, ptr, input.length).set(input);
//! const packed = seikika_call(ptr, input.length);              // BigInt: (out ptr << 32) | out len
//! const out = Number(packed >> 32n), len = Number(packed & 0xffffffffn);
//! const answer = JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, out, len)));
//! seikika_free(out, len);
//! ```
//!
//! | `op` | Input | Answer |
//! |---|---|---|
//! | `version` | | `{version}` |
//! | `problems` | `message`, `declared?` | `[Problem]` with hints |
//! | `profiles` | | the fault lab's named profiles |
//! | `sim.run` | `profile`, `seed` | a [`seikika_connect_core::sim::Report`] |
//! | `kit.new` | `records` | `{kit}`, a handle |
//! | `kit.register` / `kit.next` / `kit.reply` / `kit.results` | `kit`, `first` / – / `messages` / – | see [`seikika_connect_core::conformance::Kit`] |
//! | `host.new` | `connector`, `records` | `{host}`, a [`Sandbox`] handle |
//! | `host.frame` / `host.flush` / `host.tick` | `host`, `text` / – / –, `now` (Unix ms) | [`Step`] |
//! | `host.enqueue` | `host`, `request`, `now` | `{id}` |
//! | `host.disconnect` | `host`, `now`, `session_ms`, `random` | `{wait}`: the restart delay |
//! | `host.state` | `host`, `now` | commands, records, registration |
//! | `drop` | `kit` or `host` | `{}` |

use seikika_connect_core::backoff::Backoff;
use seikika_connect_core::check;
use seikika_connect_core::conformance::Kit;
use seikika_connect_core::hub::{Event, HubCore, Request, Snapshot, priority_name};
use seikika_connect_core::reconcile::{self, Plan};
use seikika_connect_core::session::{self, Batcher};
use seikika_connect_core::sim;
use serde::Serialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

/// What the sandbox did with one frame, flush or tick, for the page to show and act on.
#[derive(Debug, Default, Serialize)]
pub struct Step {
    /// Things that happened, in order, each with a `kind` and a `text`.
    pub events: Vec<Value>,
    /// Command lines to write to the connector now.
    pub deliver: Vec<Value>,
    /// Why the session must end, if it must. The page stops the connector and calls
    /// `host.disconnect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fatal: Option<String>,
    /// A partial batch is waiting: call `host.flush` after the idle time unless another frame
    /// arrives first.
    pub pending: bool,
    /// The idle time, in ms.
    pub idle_ms: u64,
}

/// An in-memory portal for one connector: Seikika's hub, session rules, validation and
/// reconciliation over a record map, with the page's clock.
pub struct Sandbox {
    connector: String,
    records: Vec<String>,
    hub: HubCore,
    batcher: Batcher,
    registered: bool,
    store: BTreeMap<(String, String), (Value, Option<String>)>,
    version: u64,
    backoff: Backoff,
}

fn ev(kind: &str, text: impl Into<String>, extra: Value) -> Value {
    let mut e = json!({"kind": kind, "text": text.into()});
    if let (Some(o), Value::Object(x)) = (e.as_object_mut(), extra) {
        o.extend(x);
    }
    e
}

impl Sandbox {
    /// A sandbox for `connector`, whose manifest declares `records`.
    pub fn new(connector: &str, records: Vec<String>) -> Self {
        Self {
            connector: connector.into(),
            records,
            hub: HubCore::new(),
            batcher: Batcher::new(),
            registered: false,
            store: BTreeMap::new(),
            version: 0,
            backoff: Backoff::default(),
        }
    }

    fn finish(&mut self, mut step: Step, now: u64) -> Step {
        for e in self.hub.drain_events() {
            step.events.push(match e {
                Event::Redelivered {
                    id,
                    attempt,
                    reason,
                } => ev(
                    "redelivered",
                    format!("{id} queued again for delivery {attempt}: {reason}"),
                    json!({"command_id": id}),
                ),
                Event::GaveUp { id } => ev(
                    "gave_up",
                    format!("{id} failed: its session ended three times"),
                    json!({"command_id": id}),
                ),
                Event::TimedOut { id, cancelled } => ev(
                    "timed_out",
                    format!(
                        "{id} passed its deadline{}",
                        if cancelled { "; sent cancel" } else { "" }
                    ),
                    json!({"command_id": id}),
                ),
                Event::Joined { id } => ev(
                    "joined",
                    format!("the request joined queued {id}"),
                    json!({"command_id": id}),
                ),
                Event::Opened { id } => ev(
                    "opened",
                    format!("the connector opened {id}"),
                    json!({"command_id": id}),
                ),
            });
        }
        if self.registered && step.fatal.is_none() {
            let mut out = self.hub.dispatch(&self.connector, now);
            step.deliver.append(&mut out);
            for e in self.hub.drain_events() {
                if let Event::Redelivered {
                    id,
                    attempt,
                    reason,
                } = e
                {
                    step.events.push(ev(
                        "redelivered",
                        format!("{id} queued again for delivery {attempt}: {reason}"),
                        json!({"command_id": id}),
                    ));
                }
            }
        }
        step.pending = !self.batcher.is_empty();
        step.idle_ms = session::BATCH_IDLE_MS;
        step
    }

    fn fatal(&mut self, mut step: Step, why: String, now: u64) -> Step {
        step.events.push(ev("fatal", why.clone(), json!({})));
        step.fatal = Some(why);
        self.finish(step, now)
    }

    /// One line the connector wrote.
    pub fn frame(&mut self, text: &str, now: u64) -> Step {
        let step = Step::default();
        if text.len() > seikika_connect_core::stdio::MAX_FRAME_BYTES {
            return self.fatal(step, "frame larger than 8 MiB".into(), now);
        }
        let msg: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => {
                return self.fatal(step, format!("stdout is not JSON ({e}); a connector writes one JSON object per line and logs to stderr"), now);
            }
        };
        if !self.registered {
            if let Err(e) = session::open(&msg) {
                return self.fatal(step, e, now);
            }
            self.registered = true;
            let warnings = check::capability_warnings(&msg);
            let mut step = self.ingest(vec![msg], step, now);
            self.hub.begin_session(&self.connector);
            step.events.push(ev("registered", "registered", json!({})));
            for w in warnings {
                step.events.push(ev("warning", w, json!({})));
            }
            // The welcome goes out before any command, as the server sends it.
            let welcome = self.hub.welcome(
                &self.connector,
                concat!("sandbox-", env!("CARGO_PKG_VERSION")),
            );
            step.deliver.push(welcome);
            return self.finish(step, now);
        }
        if msg["type"] == "open"
            && let Err(e) = self.hub.open(&self.connector, &msg, now)
        {
            return self.fatal(
                step,
                format!("the connector opened a command it may not: {e}"),
                now,
            );
        }
        if !self.hub.accepts_session_response(&self.connector, &msg) {
            let why = scope_reason(&msg);
            return self.fatal(
                step,
                format!("response outside the dispatched command scope: {why}"),
                now,
            );
        }
        match self.batcher.push(msg, text.len()) {
            Err(e) => self.fatal(step, e, now),
            Ok(p) => {
                let mut step = step;
                if let Some(log) = p.log {
                    step.events.push(ev(
                        "log",
                        log["message"].as_str().unwrap_or_default(),
                        json!({"level": log["level"]}),
                    ));
                }
                for batch in p.batches {
                    step = self.ingest(batch, step, now);
                    if step.fatal.is_some() {
                        return self.finish(step, now);
                    }
                }
                self.finish(step, now)
            }
        }
    }

    /// The idle timer fired: ingest the partial batch.
    pub fn flush(&mut self, now: u64) -> Step {
        let batch = self.batcher.flush();
        let step = self.ingest(batch, Step::default(), now);
        self.finish(step, now)
    }

    /// The once-a-second check: deadlines, cancels, and whether the process must be stopped.
    pub fn tick(&mut self, now: u64) -> Step {
        let mut step = Step::default();
        self.hub.expire(now);
        let cutoff = (now / 1000).saturating_sub(session::DEADLINE_GRACE_SECS);
        if self.registered && self.hub.session_overdue(&self.connector, cutoff) {
            return self.fatal(step, format!("a command is {} s past its deadline and was not completed; stopping the process", session::DEADLINE_GRACE_SECS), now);
        }
        step.events.clear();
        self.finish(step, now)
    }

    fn ingest(&mut self, batch: Vec<Value>, mut step: Step, now: u64) -> Step {
        if batch.is_empty() {
            return step;
        }
        let size = batch.len();
        let parts = check::partition(batch, &self.records);
        if !parts.rejected.is_empty() {
            let detail: Vec<String> = parts
                .rejected
                .iter()
                .flat_map(|r| {
                    r.problems
                        .iter()
                        .map(move |p| format!("message {}: {p}", r.index))
                })
                .collect();
            step.events.push(ev(
                "rejected",
                format!("batch of {size} rejected (422): {}", detail.join("; ")),
                json!({"problems": parts.rejected}),
            ));
            step.fatal = Some("the portal rejected a batch (422); the session ends".into());
            return step;
        }
        for q in &parts.quarantined {
            let detail: Vec<String> = q.problems.iter().map(ToString::to_string).collect();
            step.events.push(ev(
                "quarantined",
                format!(
                    "held back one message of {}: {}",
                    q.command_id,
                    detail.join("; ")
                ),
                json!({"command_id": q.command_id, "problems": q.problems}),
            ));
            self.hub.quarantine(&self.connector, q);
        }
        for m in parts.accepted.iter().filter(|m| m["type"] == "progress") {
            let total = m["total"]
                .as_u64()
                .map_or(String::new(), |t| format!(" of {t}"));
            step.events.push(ev(
                "progress",
                format!(
                    "{}: {}{total} {}",
                    m["command_id"].as_str().unwrap_or_default(),
                    m["done"].as_u64().unwrap_or_default(),
                    m["unit"].as_str().unwrap_or("done")
                ),
                json!({"command_id": m["command_id"]}),
            ));
        }
        self.apply_writes(&parts.accepted, size, &mut step);
        for snap in self
            .hub
            .on_messages(&self.connector, &parts.accepted, self.version, now)
        {
            self.reconcile(&snap, &mut step);
        }
        for m in &parts.accepted {
            if m["type"] == "complete" {
                let id = m["command_id"].as_str().unwrap_or_default();
                if let Some(c) = self.hub.command(id) {
                    step.events.push(ev(
                        "completed",
                        format!("{id} {}", c.status.as_str()),
                        json!({"command_id": id, "status": c.status.as_str()}),
                    ));
                }
            }
        }
        step
    }

    /// Stores the records and deletes of an accepted batch as one new input version.
    fn apply_writes(&mut self, msgs: &[Value], size: usize, step: &mut Step) {
        let writes = msgs
            .iter()
            .filter(|m| matches!(m["type"].as_str(), Some("record" | "delete")))
            .count();
        if writes > 0 {
            self.version += 1;
            for m in msgs {
                let key = (
                    m["kind"].as_str().unwrap_or_default().to_owned(),
                    m["externalId"].as_str().unwrap_or_default().to_owned(),
                );
                match m["type"].as_str() {
                    Some("record") => {
                        self.store.insert(
                            key,
                            (
                                m["data"].clone(),
                                m["observed_at"].as_str().map(str::to_owned),
                            ),
                        );
                    }
                    Some("delete") => {
                        self.store.remove(&key);
                    }
                    _ => {}
                }
            }
            step.events.push(ev(
                "ingested",
                format!(
                    "batch of {size}: {writes} writes, input version {}",
                    self.version
                ),
                json!({"version": self.version}),
            ));
        }
    }

    /// Deletes what a closed snapshot no longer reports, unless the plan holds the deletes.
    fn reconcile(&mut self, snap: &Snapshot, step: &mut Step) {
        let existing: Vec<String> = self
            .store
            .keys()
            .filter(|(k, _)| *k == snap.kind)
            .map(|(_, id)| id.clone())
            .collect();
        match reconcile::plan(&existing, &snap.seen, snap.tainted) {
            Plan::Nothing => step.events.push(ev(
                "reconciled",
                format!("snapshot of {}: nothing to delete", snap.kind),
                json!({}),
            )),
            Plan::Delete { ids } => {
                self.version += 1;
                for id in &ids {
                    self.store.remove(&(snap.kind.clone(), id.clone()));
                }
                step.events.push(ev(
                    "deleted",
                    format!(
                        "snapshot of {}: deleted {} records it no longer reports",
                        snap.kind,
                        ids.len()
                    ),
                    json!({"ids": ids}),
                ));
            }
            Plan::Hold {
                missing,
                existing,
                reason,
            } => step.events.push(ev(
                "held",
                format!(
                    "snapshot of {}: held {missing} of {existing} deletes: {reason}",
                    snap.kind
                ),
                json!({}),
            )),
        }
    }

    /// Queues a command, as a person, an agent or a freshness policy would.
    pub fn enqueue(&mut self, req: &Value, now: u64) -> String {
        let command = if req["command"] == "resync" {
            "resync"
        } else {
            "refresh"
        };
        let mut r = Request::new(
            &self.connector,
            command,
            req["priority"].as_str().unwrap_or("interactive"),
            req["timeout_ms"].as_u64().unwrap_or(10_000),
        );
        r.priority = priority_name(req["priority"].as_str().unwrap_or("interactive"));
        r.kind = req["kind"].as_str().map(str::to_owned);
        r.kinds = strings(&req["kinds"]);
        r.external_ids = strings(&req["external_ids"]);
        r.since = req["since"].as_str().map(str::to_owned);
        r.reason = req["reason"].as_str().unwrap_or("sandbox").to_owned();
        r.requested_by = "user:sandbox".into();
        self.hub.enqueue(r, now)
    }

    /// The session ended. Returns how long to wait before starting the connector again.
    pub fn disconnect(&mut self, now: u64, session_ms: u64, random: u64) -> (u64, Vec<Value>) {
        // A closed pipe is read to the end: the partial batch is ingested first.
        let mut events = vec![];
        if self.registered {
            let step = self.flush(now);
            events = step.events;
        }
        self.registered = false;
        self.batcher = Batcher::new();
        self.hub.disconnect(&self.connector, now);
        let step = self.finish(Step::default(), now);
        events.extend(step.events);
        (self.backoff.next_delay(session_ms, random), events)
    }

    /// Commands, records and registration, for the page.
    pub fn state(&mut self, now: u64) -> Value {
        self.hub.expire(now);
        let commands: Vec<Value> = self
            .hub
            .commands()
            .map(|c| serde_json::to_value(c).unwrap_or_default())
            .collect();
        let records: Vec<Value> = self.store.iter().map(|((kind, id), (data, at))| json!({"kind": kind, "externalId": id, "data": data, "observed_at": at})).collect();
        json!({
            "commands": commands,
            "records": records,
            "version": self.version,
            "registration": self.hub.registration(&self.connector),
            "in_flight": self.hub.in_flight(&self.connector),
        })
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn scope_reason(m: &Value) -> String {
    let id = m["command_id"].as_str().unwrap_or_default();
    match m["type"].as_str() {
        Some("record" | "delete" | "not_found") => format!(
            "{} for {} is not an id or kind that {id} asked for, or {id} is not running",
            m["type"].as_str().unwrap_or_default(),
            m["externalId"]
        ),
        Some("snapshot_complete") => format!("{id} is not a running resync of {}", m["kind"]),
        _ => format!("{id} is not a command delivered to this session"),
    }
}

thread_local! {
    static KITS: RefCell<HashMap<u64, Kit>> = RefCell::new(HashMap::new());
    static HOSTS: RefCell<HashMap<u64, Sandbox>> = RefCell::new(HashMap::new());
    static NEXT: RefCell<u64> = const { RefCell::new(1) };
}

fn handle() -> u64 {
    NEXT.with(|n| {
        let mut n = n.borrow_mut();
        *n += 1;
        *n
    })
}

fn with_host(req: &Value, f: impl FnOnce(&mut Sandbox, u64) -> Value) -> Value {
    let id = req["host"].as_u64().unwrap_or_default();
    let now = req["now"].as_u64().unwrap_or_default();
    HOSTS.with(|h| match h.borrow_mut().get_mut(&id) {
        Some(s) => f(s, now),
        None => json!({"error": "no such sandbox host"}),
    })
}

fn with_kit(req: &Value, f: impl FnOnce(&mut Kit) -> Value) -> Value {
    let id = req["kit"].as_u64().unwrap_or_default();
    KITS.with(|k| match k.borrow_mut().get_mut(&id) {
        Some(kit) => f(kit),
        None => json!({"error": "no such kit"}),
    })
}

/// Answers one JSON request; the whole ABI in safe Rust.
pub fn call(input: &[u8]) -> Vec<u8> {
    let req: Value = match serde_json::from_slice(input) {
        Ok(v) => v,
        Err(e) => {
            return serde_json::to_vec(&json!({"error": format!("request is not JSON: {e}")}))
                .unwrap_or_default();
        }
    };
    let to = |v: &dyn erased::Ser| v.json();
    let answer = match req["op"].as_str().unwrap_or_default() {
        "version" => json!({"version": env!("CARGO_PKG_VERSION"), "protocol": session::PROTOCOL}),
        "problems" => {
            let declared = req.get("declared").map(strings);
            to(&check::problems(&req["message"], declared.as_deref()))
        }
        "profiles" => json!(
            sim::profiles()
                .into_iter()
                .map(|(k, t, p)| json!({"key": k, "title": t, "profile": p}))
                .collect::<Vec<_>>()
        ),
        "sim.run" => {
            let profile: sim::Profile =
                serde_json::from_value(req["profile"].clone()).unwrap_or_default();
            to(&sim::run(&profile, req["seed"].as_u64().unwrap_or(1)))
        }
        "kit.new" => {
            let id = handle();
            KITS.with(|k| {
                k.borrow_mut()
                    .insert(id, Kit::new(&strings(&req["records"])))
            });
            json!({"kit": id})
        }
        "kit.register" => with_kit(&req, |k| {
            let first = req.get("first").filter(|v| !v.is_null()).cloned();
            k.on_register(first);
            json!({})
        }),
        "kit.next" => with_kit(&req, |k| to(&k.next_exchange())),
        "kit.reply" => with_kit(&req, |k| {
            k.reply(req["messages"].as_array().cloned().unwrap_or_default());
            json!({})
        }),
        "kit.results" => with_kit(&req, |k| to(&k.results())),
        "host.new" => {
            let id = handle();
            let s = Sandbox::new(
                req["connector"].as_str().unwrap_or("sandbox"),
                strings(&req["records"]),
            );
            HOSTS.with(|h| h.borrow_mut().insert(id, s));
            json!({"host": id})
        }
        "host.frame" => with_host(&req, |s, now| {
            to(&s.frame(req["text"].as_str().unwrap_or_default(), now))
        }),
        "host.flush" => with_host(&req, |s, now| to(&s.flush(now))),
        "host.tick" => with_host(&req, |s, now| to(&s.tick(now))),
        "host.enqueue" => with_host(&req, |s, now| {
            let id = s.enqueue(&req["request"], now);
            let step = s.finish(Step::default(), now);
            json!({"id": id, "step": step})
        }),
        "host.disconnect" => with_host(&req, |s, now| {
            let (wait, events) = s.disconnect(
                now,
                req["session_ms"].as_u64().unwrap_or_default(),
                req["random"].as_u64().unwrap_or_default(),
            );
            json!({"wait": wait, "events": events})
        }),
        "host.state" => with_host(&req, |s, now| s.state(now)),
        "drop" => {
            if let Some(id) = req["kit"].as_u64() {
                KITS.with(|k| k.borrow_mut().remove(&id));
            }
            if let Some(id) = req["host"].as_u64() {
                HOSTS.with(|h| h.borrow_mut().remove(&id));
            }
            json!({})
        }
        other => json!({"error": format!("unknown op `{other}`")}),
    };
    serde_json::to_vec(&answer).unwrap_or_default()
}

mod erased {
    /// Serialize anything to a JSON value without naming its type at the call site.
    pub trait Ser {
        fn json(&self) -> serde_json::Value;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap_or_default()
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod random {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        fn seikika_random(ptr: *mut u8, len: usize);
    }

    /// getrandom's custom backend.
    ///
    /// # Safety
    /// getrandom passes a writable buffer of `len` bytes.
    #[unsafe(no_mangle)]
    unsafe extern "Rust" fn __getrandom_v03_custom(
        dest: *mut u8,
        len: usize,
    ) -> Result<(), getrandom::Error> {
        // SAFETY: the host writes exactly `len` bytes at `dest`, which getrandom owns.
        unsafe { seikika_random(dest, len) };
        Ok(())
    }
}

/// Pack a leaked buffer as `(ptr << 32) | len`, exact because wasm32 pointers are 32 bits.
#[cfg(target_arch = "wasm32")]
fn leak(bytes: Vec<u8>) -> u64 {
    let mut bytes = bytes.into_boxed_slice();
    let (ptr, len) = (bytes.as_mut_ptr() as usize as u64, bytes.len() as u64);
    std::mem::forget(bytes);
    (ptr << 32) | len
}

#[cfg(target_arch = "wasm32")]
/// Allocate `len` bytes for the caller to write input into.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn seikika_alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len].into_boxed_slice();
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[cfg(target_arch = "wasm32")]
/// Free bytes from `seikika_alloc` or a result of `seikika_call`.
///
/// # Safety
/// `ptr` and `len` must come from one of those calls, and be freed once.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: the caller passes back a boxed slice this module leaked, exactly once.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

#[cfg(target_arch = "wasm32")]
/// Answer the JSON request at `ptr..ptr+len` (from `seikika_alloc`, freed here). Returns
/// `(result ptr << 32) | result len`; free the result with `seikika_free`.
///
/// # Safety
/// `ptr` and `len` must come from `seikika_alloc`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_call(ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: the caller hands over a buffer from `seikika_alloc`; it is ours to read and free.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    leak(call(&input))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(v: Value) -> Value {
        serde_json::from_slice(&call(v.to_string().as_bytes())).unwrap()
    }

    #[test]
    fn a_sandbox_session_registers_delivers_quarantines_and_completes() {
        let host =
            ask(json!({"op": "host.new", "connector": "people", "records": ["person"]}))["host"]
                .clone();
        let now = 1_800_000_000_000u64;
        let frame = |text: Value, now: u64| {
            ask(json!({"op": "host.frame", "host": host, "text": text.to_string(), "now": now}))
        };
        let reg = frame(
            json!({"type":"register","protocol":"v1","connector":"people","version":"1","instance":"p-1",
            "capabilities":{"resync":["person"],"refresh":{"person":["external_ids"]}}}),
            now,
        );
        assert!(reg.get("fatal").is_none(), "{reg}");
        let id = ask(json!({"op": "host.enqueue", "host": host, "now": now,
            "request": {"command": "refresh", "kind": "person", "external_ids": ["person:1", "person:2"]}}));
        let delivered = &id["step"]["deliver"];
        let cid = delivered[0]["command_id"].as_str().unwrap().to_owned();
        frame(json!({"type":"ack","command_id":cid}), now);
        frame(
            json!({"type":"record","kind":"person","externalId":"person:1","data":{"name":"Ada"},"command_id":cid}),
            now,
        );
        let bad = frame(
            json!({"type":"record","kind":"person","external_id":"person:2","data":{},"command_id":cid}),
            now,
        );
        assert!(bad.get("fatal").is_none(), "{bad}");
        assert_eq!(bad["pending"], true);
        let done = frame(
            json!({"type":"complete","command_id":cid,"status":"succeeded"}),
            now,
        );
        let kinds: Vec<&str> = done["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert!(
            kinds.contains(&"quarantined") && kinds.contains(&"completed"),
            "{done}"
        );
        let state = ask(json!({"op": "host.state", "host": host, "now": now}));
        assert_eq!(state["commands"][0]["status"], "partial");
        assert_eq!(state["records"].as_array().unwrap().len(), 1);
        let off = frame(
            json!({"type":"record","kind":"person","externalId":"person:9","data":{},"command_id":cid}),
            now,
        );
        assert!(off["fatal"].as_str().unwrap().contains("scope"));
    }

    #[test]
    fn the_kit_and_the_simulation_answer_through_the_abi() {
        let kit = ask(json!({"op": "kit.new", "records": ["person"]}))["kit"].clone();
        ask(json!({"op": "kit.register", "kit": kit, "first": null}));
        assert!(ask(json!({"op": "kit.next", "kit": kit})).is_null());
        assert_eq!(
            ask(json!({"op": "kit.results", "kit": kit}))[0]["passed"],
            false
        );
        let profiles = ask(json!({"op": "profiles"}));
        let mut p = profiles[0]["profile"].clone();
        p["minutes"] = json!(2);
        let r = ask(json!({"op": "sim.run", "profile": p, "seed": 3}));
        assert!(r["seikika"]["hash"].as_str().unwrap().len() == 16);
        assert_eq!(ask(json!({"op": "nope"}))["error"], "unknown op `nope`");
    }
}
