//! A deterministic simulation of a portal and one connector against a changing upstream, with
//! injected faults, run against Seikika's real rules and against a hand-rolled sync for contrast.
//!
//! Time is virtual and every random draw comes from one seed, so a run replays exactly: the same
//! seed and profile give the same [`Outcome::hash`] on every machine, natively and in the
//! browser. The Seikika arm drives [`HubCore`], [`Batcher`], [`check::partition`],
//! [`reconcile::plan`] and [`Backoff`] exactly as `seikika serve` does; only the clock, the pipes
//! and the store are simulated. The connector behaves like one built on the SDK: it acknowledges
//! on receipt, runs one command at a time, stops at its deadline and on `cancel`.
//!
//! The hand-rolled arm is the common alternative: apply each message as it arrives, mirror every
//! full read, no deadlines, no coalescing, restart at once, and nobody notices lost work.

use crate::backoff::Backoff;
use crate::check;
use crate::hub::{Event, HubCore, Request, Status};
use crate::reconcile::{self, Plan};
use crate::rng::Rng;
use crate::session::{self, Batcher};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, VecDeque};

const CONNECTOR: &str = "sim";
const KIND: &str = "service";
/// The virtual clock starts here (2026-12-05T00:00:00Z) so deadlines look like real times.
const EPOCH_MS: u64 = 1_796_342_400_000;

/// Fault and load settings for one run. Percentages are 0–100.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Median upstream call latency, in milliseconds.
    pub latency: f64,
    /// p99 latency as a multiple of the median.
    pub tail: f64,
    /// Chance a full read crashes the connector part-way.
    pub crash: f64,
    /// Chance each record is malformed (an id without its kind prefix).
    pub malformed: f64,
    /// Chance an upstream call fails with 503.
    pub error: f64,
    /// Chance a full read gets an empty page from the upstream.
    pub empty: f64,
    /// Chance an upstream call hangs for 60 s.
    pub stall: f64,
    /// Interactive refresh requests per second.
    pub rate: f64,
    /// Identical requests per refresh (a herd of clients).
    pub herd: u32,
    /// Virtual minutes to run.
    pub minutes: f64,
    /// Records the upstream starts with.
    pub items: usize,
}

impl Default for Profile {
    fn default() -> Self {
        profiles()[0].2.clone()
    }
}

/// The named profiles the fault lab offers: (key, title, profile).
pub fn profiles() -> Vec<(&'static str, &'static str, Profile)> {
    let p = |latency, tail, crash, malformed, error, empty, stall, rate, herd, minutes| Profile {
        latency,
        tail,
        crash,
        malformed,
        error,
        empty,
        stall,
        rate,
        herd,
        minutes,
        items: 120,
    };
    vec![
        (
            "calm",
            "Calm",
            p(20.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1, 10.0),
        ),
        (
            "bad",
            "Bad day",
            p(120.0, 8.0, 4.0, 0.3, 10.0, 20.0, 0.2, 0.5, 2, 15.0),
        ),
        (
            "herd",
            "Thundering herd",
            p(80.0, 6.0, 0.0, 0.0, 2.0, 0.0, 0.0, 3.0, 6, 10.0),
        ),
        (
            "hostile",
            "Hostile upstream",
            p(60.0, 8.0, 10.0, 3.0, 25.0, 40.0, 3.0, 1.0, 1, 15.0),
        ),
    ]
}

/// Which host runs the portal side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    /// Seikika's rules.
    Seikika,
    /// A hand-rolled sync.
    HandRolled,
}

/// A connector restart.
#[derive(Debug, Clone, Serialize)]
pub struct Restart {
    /// When the session ended, in virtual ms.
    pub t: u64,
    /// How long the host waited before starting again.
    pub wait: u64,
    /// Why the session ended.
    pub reason: String,
}

/// A notable moment, for the timeline.
#[derive(Debug, Clone, Serialize)]
pub struct Note {
    /// Virtual ms.
    pub t: u64,
    /// `restart`, `held`, `redelivered`, `gave_up`, `timed_out`, `quarantined` or `rejected`.
    pub kind: String,
    /// What happened.
    pub text: String,
}

/// What one arm did.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome {
    /// FNV-1a of every frame the connector wrote, with its virtual time.
    pub hash: String,
    /// (virtual ms, share of upstream records the catalog holds current), every 5 s.
    pub fresh: Vec<(u64, f64)>,
    /// Mean of `fresh`.
    pub mean_fresh: f64,
    /// Lowest freshness after the first full read had time to land (70 s).
    pub min_fresh: f64,
    /// Times freshness fell 40 points or more between samples.
    pub collapses: u32,
    /// Records with a malformed id in the catalog at the end.
    pub garbage: u32,
    /// Refresh requests still unanswered 15 s after they were made.
    pub waited: u32,
    /// Refresh requests that never reached a terminal state.
    pub unfinished: u32,
    /// Terminal states of refresh requests.
    pub outcomes: BTreeMap<String, u32>,
    /// Latency of each refresh request that finished, in ms.
    pub latencies: Vec<u64>,
    /// Calls the connector made to the upstream.
    pub upstream_calls: u32,
    /// Connector restarts.
    pub restarts: Vec<Restart>,
    /// Snapshots whose deletes were held.
    pub held: u32,
    /// Messages quarantined.
    pub quarantined: u32,
    /// Batches rejected whole.
    pub rejected: u32,
    /// Deliveries repeated after a lost session.
    pub redelivered: u32,
    /// Commands whose deliveries ran out.
    pub gave_up: u32,
    /// Refresh requests made.
    pub requests: u32,
    /// Commands sent to the connector.
    pub commands: u32,
    /// Most commands delivered and unfinished at once.
    pub max_in_flight: u32,
    /// Most commands in flight that the connector declared it can run.
    pub declared_concurrency: u32,
    /// Interactive commands in flight when a session ended, and never finished.
    pub lost: u32,
    /// Upstream records missing from the catalog at the end.
    pub missing_at_end: u32,
    /// Notable moments, at most 300.
    pub notes: Vec<Note>,
}

/// One invariant, judged for both arms.
#[derive(Debug, Clone, Serialize)]
pub struct Invariant {
    /// Short name.
    pub name: String,
    /// Why it matters and which rule keeps it.
    pub why: String,
    /// Seikika's value.
    pub seikika: String,
    /// The hand-rolled value.
    pub hand_rolled: String,
    /// Whether Seikika holds it.
    pub seikika_holds: bool,
    /// Whether the hand-rolled sync holds it.
    pub hand_rolled_holds: bool,
}

/// Both arms of one seeded run.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// The seed.
    pub seed: u64,
    /// The settings.
    pub profile: Profile,
    /// Seikika's run.
    pub seikika: Outcome,
    /// The hand-rolled run.
    pub hand_rolled: Outcome,
    /// The invariants, judged.
    pub invariants: Vec<Invariant>,
}

/// Runs both arms with one seed.
pub fn run(profile: &Profile, seed: u64) -> Report {
    let a = simulate(profile, seed, Arm::Seikika);
    let b = simulate(profile, seed, Arm::HandRolled);
    let invariants = judge(&a, &b);
    Report {
        seed,
        profile: profile.clone(),
        seikika: a,
        hand_rolled: b,
        invariants,
    }
}

fn judge(a: &Outcome, b: &Outcome) -> Vec<Invariant> {
    let inv = |name: &str, why: &str, f: &dyn Fn(&Outcome) -> (String, bool)| {
        let (sa, ha) = f(a);
        let (sb, hb) = f(b);
        Invariant {
            name: name.into(),
            why: why.into(),
            seikika: sa,
            hand_rolled: sb,
            seikika_holds: ha,
            hand_rolled_holds: hb,
        }
    };
    vec![
        inv(
            "The catalog never collapses",
            "An empty or broken page must not be mirrored. Seikika holds a resync's deletes at 90% of a kind, and when a quarantined message hid an id.",
            &|o| (o.collapses.to_string(), o.collapses == 0),
        ),
        inv(
            "No malformed id reaches the catalog",
            "Every message is validated. An invalid result of a known command is quarantined and reported on it; the rest of its batch is kept.",
            &|o| (o.garbage.to_string(), o.garbage == 0),
        ),
        inv(
            "Every refresh request ends",
            "Deadlines end every command; a cancel tells the connector to stop.",
            &|o| (o.unfinished.to_string(), o.unfinished == 0),
        ),
        inv(
            "No refresh waits 15 s past its request",
            "Interactive requests carry a 10 s deadline and go first.",
            &|o| (o.waited.to_string(), o.waited == 0),
        ),
        inv(
            "A crash loses no delivered work",
            "Work in flight when a session ends is delivered again, with the same id, up to three times.",
            &|o| (o.lost.to_string(), o.lost == 0),
        ),
        inv(
            "Never more in flight than the connector declared",
            "Delivery stops at max_concurrency; queued duplicates join one command.",
            &|o| {
                (
                    format!("{} of {}", o.max_in_flight, o.declared_concurrency),
                    o.max_in_flight <= o.declared_concurrency,
                )
            },
        ),
    ]
}

#[derive(Debug, Clone)]
enum Act {
    Wait,
    Fail,
    Record(String, u64, bool),
    Snapshot,
    Call(String),
    Answer(String),
    Crash,
    Finish,
}

#[derive(Debug)]
struct Running {
    id: String,
    deadline_ms: Option<u64>,
    script: VecDeque<(u64, Act)>,
    errors: Vec<Value>,
}

#[derive(Debug)]
struct Proc {
    n: u32,
    alive: bool,
    registered: bool,
    queue: VecDeque<Value>,
    running: Option<Running>,
    epoch: u64,
    idle_tok: u64,
    started: u64,
    batcher: Batcher,
}

#[derive(Debug)]
enum Ev {
    Mutate,
    Start,
    Register(u32),
    Deliver(u32, Value),
    Step(u32, u64),
    Idle(u32, u64),
    Request,
    Herd(Vec<String>),
    Resync,
    HostTick,
    Sample,
}

struct Fnv(u64);
impl Fnv {
    fn add(&mut self, s: &str) {
        for b in s.bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

/// The hand-rolled host's state.
#[derive(Default)]
struct Naive {
    seq: u64,
    queue: Vec<String>,
    cmds: BTreeMap<String, (String, Vec<String>, Status, Option<u64>)>,
    seen: HashMap<String, BTreeSet<String>>,
    in_flight: BTreeSet<String>,
}

struct Sim<'a> {
    p: &'a Profile,
    arm: Arm,
    now: u64,
    seq: u64,
    queue: BinaryHeap<Reverse<(u64, u64)>>,
    events: HashMap<u64, Ev>,
    truth: BTreeMap<String, u64>,
    next_id: usize,
    store: BTreeMap<String, u64>,
    version: u64,
    hub: HubCore,
    naive: Naive,
    proc: Option<Proc>,
    procs: u32,
    backoff: Backoff,
    upstream: Rng,
    requests: Rng,
    faults: Rng,
    host: Rng,
    hash: Fnv,
    requested: Vec<(String, u64)>,
    out: Outcome,
}

/// Runs one arm.
pub fn simulate(profile: &Profile, seed: u64, arm: Arm) -> Outcome {
    let mut s = Sim {
        p: profile,
        arm,
        now: 0,
        seq: 0,
        queue: BinaryHeap::new(),
        events: HashMap::new(),
        truth: BTreeMap::new(),
        next_id: 0,
        store: BTreeMap::new(),
        version: 0,
        hub: HubCore::new(),
        naive: Naive::default(),
        proc: None,
        procs: 0,
        backoff: Backoff::default(),
        upstream: Rng::new(seed.wrapping_mul(7).wrapping_add(1)),
        requests: Rng::new(seed.wrapping_mul(7).wrapping_add(2)),
        faults: Rng::new(seed.wrapping_mul(7).wrapping_add(3)),
        host: Rng::new(seed.wrapping_mul(7).wrapping_add(4)),
        hash: Fnv(0xcbf2_9ce4_8422_2325),
        requested: vec![],
        out: Outcome {
            declared_concurrency: 1,
            ..Outcome::default()
        },
    };
    for _ in 0..profile.items {
        s.add_item();
    }
    let end = (profile.minutes * 60_000.0) as u64 * 1000;
    s.at(1_000_000, Ev::Mutate);
    s.at(3_000_000, Ev::Request);
    s.at(500_000, Ev::Resync);
    s.at(1_000_000, Ev::HostTick);
    s.at(5_000_000, Ev::Sample);
    s.start();
    let mut guard = 0u32;
    while let Some(Reverse((t, id))) = s.queue.peek().copied() {
        if t > end || guard > 2_000_000 {
            break;
        }
        guard += 1;
        s.queue.pop();
        s.now = t;
        if let Some(ev) = s.events.remove(&id) {
            s.handle(ev);
        }
    }
    s.now = end;
    s.score();
    s.out
}

impl Sim<'_> {
    fn ms(&self) -> u64 {
        self.now / 1000
    }

    fn wall_ms(&self) -> u64 {
        EPOCH_MS + self.ms()
    }

    fn at(&mut self, t_us: u64, ev: Ev) {
        self.seq += 1;
        self.queue.push(Reverse((t_us, self.seq)));
        self.events.insert(self.seq, ev);
    }

    fn after(&mut self, dt_us: u64, ev: Ev) {
        self.at(self.now + dt_us, ev);
    }

    fn note(&mut self, kind: &str, text: String) {
        if self.out.notes.len() < 300 {
            self.out.notes.push(Note {
                t: self.ms(),
                kind: kind.into(),
                text,
            });
        }
    }

    fn add_item(&mut self) {
        self.truth.insert(format!("service:s{}", self.next_id), 0);
        self.next_id += 1;
    }

    fn exp(rng: &mut Rng, mean: f64) -> f64 {
        -libm::log(1.0 - rng.unit()) * mean
    }

    /// One upstream call's latency in µs: log-normal around the median, with stalls.
    fn latency(&mut self) -> u64 {
        self.out.upstream_calls += 1;
        if self.faults.chance(self.p.stall / 100.0) {
            return 60_000_000;
        }
        let (u1, u2) = (self.faults.unit(), self.faults.unit());
        let z = libm::sqrt(-2.0 * libm::log(1.0 - u1)) * libm::cos(2.0 * std::f64::consts::PI * u2);
        let ms = (self.p.latency * libm::exp(z * libm::log(self.p.tail.max(1.01)) / 2.33)).max(1.0);
        (ms * 1000.0) as u64
    }

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Mutate => {
                let r = self.upstream.unit();
                let n = self.truth.len();
                if r < 0.03 && n > 0 {
                    let k = self
                        .truth
                        .keys()
                        .nth(self.upstream.below(n))
                        .cloned()
                        .expect("key");
                    self.truth.remove(&k);
                } else if r < 0.06 || n == 0 {
                    self.add_item();
                } else {
                    let i = self.upstream.below(n);
                    if let Some(v) = self.truth.values_mut().nth(i) {
                        *v += 1;
                    }
                }
                let dt = Self::exp(&mut self.upstream, 1_500_000.0) as u64;
                self.after(dt, Ev::Mutate);
            }
            Ev::Start => self.start(),
            Ev::Register(n) => {
                let msg = json!({"type": "register", "protocol": "v1", "connector": CONNECTOR, "version": "1.0.0",
                    "instance": format!("sim-{n}"),
                    "capabilities": {"refresh": {KIND: ["external_ids"]}, "resync": [KIND], "max_concurrency": 1}});
                self.send(n, msg);
            }
            Ev::Deliver(n, cmd) => self.deliver(n, cmd),
            Ev::Step(n, g) => self.step(n, g),
            Ev::Idle(n, tok) => {
                if let Some(p) = self.proc.as_mut()
                    && p.n == n
                    && p.alive
                    && p.idle_tok == tok
                {
                    let batch = p.batcher.flush();
                    self.ingest(batch);
                }
            }
            Ev::Request => {
                let n = self.truth.len();
                let mut ids = vec![
                    self.truth
                        .keys()
                        .nth(self.requests.below(n))
                        .cloned()
                        .unwrap_or_else(|| "service:none".into()),
                ];
                if self.requests.chance(0.1) {
                    ids.push(format!("service:gone{}", self.requests.below(9)));
                }
                for k in 0..self.p.herd.max(1) {
                    let d = if k == 0 {
                        0
                    } else {
                        (self.requests.unit() * 400_000.0) as u64
                    };
                    self.after(d, Ev::Herd(ids.clone()));
                }
                let dt = Self::exp(&mut self.requests, 1_000_000.0 / self.p.rate.max(0.01)) as u64;
                self.after(dt.max(1), Ev::Request);
            }
            Ev::Herd(ids) => {
                let id = self.enqueue_refresh(ids);
                self.requested.push((id, self.ms()));
                self.out.requests += 1;
                self.pump();
            }
            Ev::Resync => {
                self.enqueue_resync();
                self.pump();
                self.after(60_000_000, Ev::Resync);
            }
            Ev::HostTick => {
                if self.arm == Arm::Seikika {
                    let wall = self.wall_ms();
                    self.hub.expire(wall);
                    self.drain_hub_events();
                    let overdue = self.hub.session_overdue(
                        CONNECTOR,
                        (wall / 1000).saturating_sub(session::DEADLINE_GRACE_SECS),
                    );
                    if overdue {
                        self.end_session("connector command exceeded its deadline".into(), false);
                    } else {
                        self.pump();
                    }
                }
                self.after(1_000_000, Ev::HostTick);
            }
            Ev::Sample => {
                let ok = self
                    .truth
                    .iter()
                    .filter(|(k, v)| self.store.get(*k) == Some(v))
                    .count();
                let f = if self.truth.is_empty() {
                    1.0
                } else {
                    ok as f64 / self.truth.len() as f64
                };
                self.out.fresh.push((self.ms(), f));
                self.after(5_000_000, Ev::Sample);
            }
        }
    }

    fn enqueue_refresh(&mut self, ids: Vec<String>) -> String {
        if self.arm == Arm::Seikika {
            let mut r = Request::new(CONNECTOR, "refresh", "interactive", 10_000);
            r.kind = Some(KIND.into());
            r.external_ids = ids;
            r.reason = "a person opened the entity".into();
            let id = self.hub.enqueue(r, self.wall_ms());
            self.drain_hub_events();
            id
        } else {
            self.naive_enqueue("refresh", ids)
        }
    }

    fn enqueue_resync(&mut self) {
        if self.arm == Arm::Seikika {
            let mut r = Request::new(CONNECTOR, "resync", "freshness", 120_000);
            r.kinds = vec![KIND.into()];
            r.reason = "freshness policy 1m".into();
            self.hub.enqueue(r, self.wall_ms());
        } else {
            self.naive_enqueue("resync", vec![]);
        }
    }

    fn naive_enqueue(&mut self, command: &str, ids: Vec<String>) -> String {
        self.naive.seq += 1;
        let id = format!("cmd_{}", self.naive.seq);
        self.naive
            .cmds
            .insert(id.clone(), (command.into(), ids, Status::Pending, None));
        self.naive.queue.push(id.clone());
        id
    }

    fn start(&mut self) {
        self.procs += 1;
        let n = self.procs;
        self.proc = Some(Proc {
            n,
            alive: true,
            registered: false,
            queue: VecDeque::new(),
            running: None,
            epoch: 0,
            idle_tok: 0,
            started: self.ms(),
            batcher: Batcher::new(),
        });
        self.after(30_000, Ev::Register(n));
    }

    fn alive(&self, n: u32) -> bool {
        self.proc.as_ref().is_some_and(|p| p.n == n && p.alive)
    }

    /// The connector writes one frame.
    fn send(&mut self, n: u32, msg: Value) {
        if !self.alive(n) {
            return;
        }
        let text = msg.to_string();
        self.hash.add(&self.ms().to_string());
        self.hash.add(&text);
        if self.arm == Arm::HandRolled {
            return self.naive_frame(msg);
        }
        let registered = self.proc.as_ref().is_some_and(|p| p.registered);
        if !registered {
            if let Err(e) = session::open(&msg) {
                return self.end_session(e, false);
            }
            self.proc.as_mut().expect("alive").registered = true;
            self.ingest(vec![msg]);
            self.hub.begin_session(CONNECTOR);
            self.pump();
            return;
        }
        if !self.hub.accepts_session_response(CONNECTOR, &msg) {
            return self.end_session(
                "connector response outside the dispatched command scope".into(),
                false,
            );
        }
        let pushed = self
            .proc
            .as_mut()
            .expect("alive")
            .batcher
            .push(msg, text.len());
        match pushed {
            Err(e) => self.end_session(e, false),
            Ok(p) => {
                for batch in p.batches {
                    if !self.alive(n) {
                        return;
                    }
                    self.ingest(batch);
                }
                if let Some(proc) = self.proc.as_mut()
                    && proc.alive
                    && !proc.batcher.is_empty()
                {
                    proc.idle_tok += 1;
                    let tok = proc.idle_tok;
                    self.after(session::BATCH_IDLE_MS * 1000, Ev::Idle(n, tok));
                }
            }
        }
    }

    /// The server's ingest path for one batch.
    fn ingest(&mut self, batch: Vec<Value>) {
        if batch.is_empty() {
            return;
        }
        let parts = check::partition(batch, &[KIND.to_owned()]);
        if !parts.rejected.is_empty() {
            self.out.rejected += 1;
            let why = parts.rejected[0]
                .problems
                .first()
                .map(ToString::to_string)
                .unwrap_or_default();
            self.note("rejected", format!("batch rejected: {why}"));
            return self.end_session("connector batch rejected (422)".into(), false);
        }
        let changes = parts
            .accepted
            .iter()
            .any(|m| matches!(m["type"].as_str(), Some("record" | "delete")));
        if changes {
            self.version += 1;
            for m in &parts.accepted {
                let ext = m["externalId"].as_str().unwrap_or_default().to_owned();
                match m["type"].as_str() {
                    Some("record") => {
                        self.store.insert(ext, m["data"]["v"].as_u64().unwrap_or(0));
                    }
                    Some("delete") => {
                        self.store.remove(&ext);
                    }
                    _ => {}
                }
            }
        }
        for q in &parts.quarantined {
            self.out.quarantined += 1;
            self.hub.quarantine(CONNECTOR, q);
            let first = q
                .problems
                .first()
                .map(ToString::to_string)
                .unwrap_or_default();
            self.note("quarantined", format!("{}: {first}", q.command_id));
        }
        let wall = self.wall_ms();
        let snaps = self
            .hub
            .on_messages(CONNECTOR, &parts.accepted, self.version, wall);
        for snap in snaps {
            let existing: Vec<String> = self.store.keys().cloned().collect();
            match reconcile::plan(&existing, &snap.seen, snap.tainted) {
                Plan::Nothing => {}
                Plan::Delete { ids } => {
                    self.version += 1;
                    for id in ids {
                        self.store.remove(&id);
                    }
                }
                Plan::Hold {
                    missing,
                    existing,
                    reason,
                } => {
                    self.out.held += 1;
                    self.note(
                        "held",
                        format!("held {missing} of {existing} deletes: {reason}"),
                    );
                }
            }
        }
        self.drain_hub_events();
        self.pump();
    }

    fn drain_hub_events(&mut self) {
        for e in self.hub.drain_events() {
            match e {
                Event::Redelivered {
                    id,
                    attempt,
                    reason,
                } => {
                    self.out.redelivered += 1;
                    self.note(
                        "redelivered",
                        format!("{id} again (delivery {attempt}): {reason}"),
                    );
                }
                Event::Opened { .. } => {}
                Event::GaveUp { id } => {
                    self.out.gave_up += 1;
                    self.note("gave_up", format!("{id} failed after three deliveries"));
                }
                Event::TimedOut { id, cancelled } => {
                    self.note(
                        "timed_out",
                        format!(
                            "{id} passed its deadline{}",
                            if cancelled { "; cancel sent" } else { "" }
                        ),
                    );
                }
                Event::Joined { .. } => {}
            }
        }
    }

    fn pump(&mut self) {
        let Some(n) = self
            .proc
            .as_ref()
            .filter(|p| p.alive && p.registered)
            .map(|p| p.n)
        else {
            return;
        };
        let msgs = if self.arm == Arm::Seikika {
            let m = self.hub.dispatch(CONNECTOR, self.wall_ms());
            self.drain_hub_events();
            let inflight = self.hub.in_flight(CONNECTOR).len() as u32;
            self.out.max_in_flight = self.out.max_in_flight.max(inflight);
            m
        } else {
            let ids = std::mem::take(&mut self.naive.queue);
            let mut m = vec![];
            for id in ids {
                let (command, ext, _, _) = &self.naive.cmds[&id];
                self.naive.seen.insert(id.clone(), BTreeSet::new());
                self.naive.in_flight.insert(id.clone());
                m.push(if command == "refresh" {
                    json!({"type":"command","command_id":id,"command":"refresh","kind":KIND,"external_ids":ext})
                } else {
                    json!({"type":"command","command_id":id,"command":"resync","kinds":[KIND]})
                });
            }
            self.out.max_in_flight = self
                .out
                .max_in_flight
                .max(self.naive.in_flight.len() as u32);
            m
        };
        for cmd in msgs {
            if cmd["command"] != "cancel" {
                self.out.commands += 1;
            }
            self.after(1_000, Ev::Deliver(n, cmd));
        }
    }

    /// The connector reads a command line: acknowledge on receipt, queue, or cancel.
    fn deliver(&mut self, n: u32, cmd: Value) {
        if !self.alive(n) {
            return;
        }
        let id = cmd["command_id"].as_str().unwrap_or_default().to_owned();
        if cmd["command"] == "cancel" {
            if self.arm == Arm::HandRolled {
                return;
            }
            let target = cmd["target"].as_str().unwrap_or_default();
            let p = self.proc.as_mut().expect("alive");
            if p.running.as_ref().is_some_and(|r| r.id == target) {
                p.epoch += 1;
                let r = p.running.as_mut().expect("running");
                r.script = VecDeque::from([(0, Act::Finish)]);
                r.errors = vec![json!({"code":"cancelled","message":"cancelled by Seikika"})];
                let g = p.epoch;
                self.after(0, Ev::Step(n, g));
            } else if let Some(pos) = p.queue.iter().position(|c| c["command_id"] == target) {
                p.queue.remove(pos);
                let msg = json!({"type":"complete","command_id":target,"status":"cancelled"});
                self.send(n, msg);
            }
            return;
        }
        self.send(n, json!({"type":"ack","command_id":id}));
        if let Some(p) = self.proc.as_mut().filter(|p| p.alive) {
            p.queue.push_back(cmd);
        }
        self.work(n);
    }

    fn work(&mut self, n: u32) {
        let Some(p) = self.proc.as_mut().filter(|p| p.n == n && p.alive) else {
            return;
        };
        if p.running.is_some() {
            return;
        }
        let Some(cmd) = p.queue.pop_front() else {
            return;
        };
        let id = cmd["command_id"].as_str().unwrap_or_default().to_owned();
        let deadline_ms = if self.arm == Arm::Seikika {
            cmd["deadline"]
                .as_str()
                .and_then(crate::time::parse_rfc3339)
                .map(|s| (s + 1) * 1000 - EPOCH_MS)
        } else {
            None
        };
        let mut script = VecDeque::new();
        if cmd["command"] == "resync" {
            script.push_back((0, Act::Wait));
            if self.faults.chance(self.p.error / 100.0) {
                script.push_back((0, Act::Fail));
            } else {
                let items: Vec<(String, u64)> = if self.faults.chance(self.p.empty / 100.0) {
                    vec![]
                } else {
                    self.truth.iter().map(|(k, v)| (k.clone(), *v)).collect()
                };
                let crash_at = if self.faults.chance(self.p.crash / 100.0) {
                    Some(self.faults.below(items.len().max(1)))
                } else {
                    None
                };
                for (i, (k, v)) in items.into_iter().enumerate() {
                    if crash_at == Some(i) {
                        script.push_back((200, Act::Crash));
                        break;
                    }
                    let bad = self.faults.chance(self.p.malformed / 100.0);
                    script.push_back((200, Act::Record(k, v, bad)));
                }
                script.push_back((200, Act::Snapshot));
            }
        } else {
            for ext in cmd["external_ids"].as_array().into_iter().flatten() {
                script.push_back((0, Act::Call(ext.as_str().unwrap_or_default().to_owned())));
            }
        }
        script.push_back((1_000, Act::Finish));
        let p = self.proc.as_mut().expect("alive");
        p.running = Some(Running {
            id,
            deadline_ms,
            script,
            errors: vec![],
        });
        p.epoch += 1;
        let g = p.epoch;
        self.after(0, Ev::Step(n, g));
    }

    fn running(&mut self) -> &mut Running {
        self.proc
            .as_mut()
            .and_then(|p| p.running.as_mut())
            .expect("a running command")
    }

    fn step(&mut self, n: u32, g: u64) {
        let now = self.ms();
        let Some(p) = self
            .proc
            .as_mut()
            .filter(|p| p.n == n && p.alive && p.epoch == g)
        else {
            return;
        };
        let Some(r) = p.running.as_mut() else {
            return;
        };
        let id = r.id.clone();
        // The SDK stops a command at its deadline, even mid-call.
        if r.deadline_ms.is_some_and(|d| now >= d)
            && !matches!(r.script.front(), Some((_, Act::Finish)))
        {
            r.script = VecDeque::from([(0, Act::Finish)]);
            r.errors = vec![
                json!({"code":"deadline_exceeded","message":"the command passed its deadline"}),
            ];
        }
        let Some((_, act)) = r.script.pop_front() else {
            return;
        };
        let mut delay = 0;
        match act {
            Act::Wait => delay = self.latency(),
            Act::Fail => {
                let r = self.running();
                r.errors =
                    vec![json!({"code":"source","message":"upstream 503 on the first page"})];
                r.script = VecDeque::from([(0, Act::Finish)]);
            }
            Act::Record(k, v, bad) => {
                let ext = if bad {
                    k.trim_start_matches("service:").to_owned()
                } else {
                    k
                };
                let msg = json!({"type":"record","kind":KIND,"externalId":ext,"data":{"v":v},"command_id":id});
                self.send(n, msg);
            }
            Act::Snapshot => self.send(
                n,
                json!({"type":"snapshot_complete","kind":KIND,"command_id":id}),
            ),
            Act::Call(ext) => {
                delay = self.latency();
                let failed = self.faults.chance(self.p.error / 100.0);
                let r = self.running();
                if failed {
                    r.errors.push(json!({"code":"upstream_unavailable","message":"upstream 503","externalId":ext}));
                } else {
                    r.script.push_front((0, Act::Answer(ext)));
                }
            }
            Act::Answer(ext) => {
                let msg = match self.truth.get(&ext) {
                    Some(v) => {
                        json!({"type":"record","kind":KIND,"externalId":ext,"data":{"v":v},"command_id":id})
                    }
                    None => {
                        json!({"type":"not_found","kind":KIND,"externalId":ext,"command_id":id})
                    }
                };
                self.send(n, msg);
            }
            Act::Crash => return self.end_session("process exited: crash".into(), true),
            Act::Finish => {
                let Some(r) = self
                    .proc
                    .as_mut()
                    .filter(|p| p.alive)
                    .and_then(|p| p.running.take())
                else {
                    return;
                };
                let status = match r.errors.first().and_then(|e| e["code"].as_str()) {
                    None => "succeeded",
                    Some("cancelled" | "deadline_exceeded") => "cancelled",
                    Some("source") => "failed",
                    Some(_) => "partial",
                };
                let mut msg = json!({"type":"complete","command_id":r.id,"status":status});
                if !r.errors.is_empty() {
                    msg["errors"] = json!(r.errors);
                }
                self.send(n, msg);
                return self.work(n);
            }
        }
        let now_us = self.now;
        let Some(p) = self
            .proc
            .as_mut()
            .filter(|p| p.n == n && p.alive && p.epoch == g)
        else {
            return;
        };
        let Some(r) = p.running.as_ref() else {
            return;
        };
        let t = now_us + delay + r.script.front().map_or(0, |(d, _)| *d);
        let at = r.deadline_ms.map_or(t, |d| t.min((d * 1000).max(now_us)));
        self.at(at, Ev::Step(n, g));
    }

    /// The session ends: by a crash (the pipe closes, so the partial batch is read first) or
    /// because the host stopped it.
    fn end_session(&mut self, reason: String, eof: bool) {
        let Some(p) = self.proc.as_mut().filter(|p| p.alive) else {
            return;
        };
        let started = p.started;
        let n = p.n;
        if eof && self.arm == Arm::Seikika && p.registered {
            let batch = p.batcher.flush();
            self.ingest(batch);
            if !self.alive(n) {
                return;
            }
        }
        let p = self.proc.as_mut().expect("alive");
        p.alive = false;
        let wait = if self.arm == Arm::Seikika {
            let wall = self.wall_ms();
            self.hub.disconnect(CONNECTOR, wall);
            self.drain_hub_events();
            let r = self.host.next_u64();
            self.backoff.next_delay(self.ms() - started, r)
        } else {
            // Nobody notices lost work: in-flight commands stay pending.
            self.naive.in_flight.clear();
            50
        };
        self.out.restarts.push(Restart {
            t: self.ms(),
            wait,
            reason: reason.clone(),
        });
        self.note("restart", format!("{reason}; restarting in {wait} ms"));
        self.after(wait * 1000, Ev::Start);
    }

    /// The hand-rolled host: apply each frame at once, mirror every full read.
    fn naive_frame(&mut self, msg: Value) {
        let n = self.proc.as_ref().map_or(0, |p| p.n);
        let cid = msg["command_id"].as_str().unwrap_or_default().to_owned();
        let ext = msg["externalId"].as_str().unwrap_or_default().to_owned();
        match msg["type"].as_str() {
            Some("register") => {
                self.proc.as_mut().expect("alive").registered = true;
                self.pump();
            }
            Some("record") => {
                self.store
                    .insert(ext.clone(), msg["data"]["v"].as_u64().unwrap_or(0));
                if let Some(seen) = self.naive.seen.get_mut(&cid) {
                    seen.insert(ext);
                }
            }
            Some("complete") => {
                self.naive.in_flight.remove(&cid);
                let status = match msg["status"].as_str() {
                    Some("succeeded") => Status::Succeeded,
                    Some("partial") => Status::Partial,
                    Some("cancelled") => Status::Cancelled,
                    _ => Status::Failed,
                };
                let now = self.ms();
                if let Some(c) = self.naive.cmds.get_mut(&cid) {
                    if c.0 == "resync" && status != Status::Failed {
                        let seen = self.naive.seen.remove(&cid).unwrap_or_default();
                        self.store.retain(|k, _| seen.contains(k));
                    }
                    c.2 = status;
                    c.3 = Some(now);
                }
            }
            _ => {}
        }
        let _ = n;
    }

    fn status_of(&self, id: &str) -> (String, Option<u64>) {
        if self.arm == Arm::Seikika {
            self.hub
                .command(id)
                .map_or(("unfinished".into(), None), |c| {
                    if c.status.terminal() {
                        (
                            c.status.as_str().into(),
                            c.finished_ms.map(|f| f - EPOCH_MS),
                        )
                    } else {
                        ("unfinished".into(), None)
                    }
                })
        } else {
            self.naive
                .cmds
                .get(id)
                .map_or(("unfinished".into(), None), |c| match c.3 {
                    Some(t) => (c.2.as_str().into(), Some(t)),
                    None => ("unfinished".into(), None),
                })
        }
    }

    fn score(&mut self) {
        let end = self.ms();
        let requested = std::mem::take(&mut self.requested);
        for (id, created) in &requested {
            if *created + 15_000 > end {
                continue;
            }
            let (status, done) = self.status_of(id);
            *self.out.outcomes.entry(status.clone()).or_default() += 1;
            if status == "unfinished" {
                self.out.unfinished += 1;
            }
            let took = done.map_or(end - created, |d| d.saturating_sub(*created));
            if done.is_some() {
                self.out.latencies.push(took);
            }
            if took > 15_000 {
                self.out.waited += 1;
            }
            if status == "failed"
                && self.arm == Arm::Seikika
                && self
                    .hub
                    .command(id)
                    .is_some_and(|c| c.errors.iter().any(|e| e["code"] == "disconnected"))
            {
                self.out.lost += 1;
            }
        }
        if self.arm == Arm::HandRolled {
            // Work in flight when a session ended and never answered: lost.
            self.out.lost = requested
                .iter()
                .filter(|(id, c)| {
                    *c + 15_000 <= end
                        && self
                            .naive
                            .cmds
                            .get(id)
                            .is_some_and(|c| c.3.is_none() && !self.naive.queue.contains(id))
                })
                .count() as u32;
        }
        self.out.garbage = self
            .store
            .keys()
            .filter(|k| !check::well_formed_external_id(k))
            .count() as u32;
        self.out.missing_at_end = self
            .truth
            .keys()
            .filter(|k| !self.store.contains_key(*k))
            .count() as u32;
        let fresh = &self.out.fresh;
        self.out.mean_fresh = if fresh.is_empty() {
            0.0
        } else {
            fresh.iter().map(|(_, f)| f).sum::<f64>() / fresh.len() as f64
        };
        self.out.min_fresh = fresh
            .iter()
            .filter(|(t, _)| *t > 70_000)
            .map(|(_, f)| *f)
            .fold(1.0, f64::min);
        self.out.collapses = fresh.windows(2).filter(|w| w[0].1 - w[1].1 >= 0.4).count() as u32;
        self.out.hash = format!("{:016x}", self.hash.0);
    }
}

/// The value at quantile `q` (0–1) of `values`, or 0 when empty.
pub fn quantile(values: &[u64], q: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    v[((v.len() - 1) as f64 * q).round() as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_replays_exactly() {
        let (_, _, p) = profiles().swap_remove(1);
        let first = simulate(&p, 7, Arm::Seikika);
        let again = simulate(&p, 7, Arm::Seikika);
        assert_eq!(first.hash, again.hash);
    }

    /// Seed 1 of every profile replays to these hashes natively, and in the browser engine:
    /// npm/site/scripts/connector-sandbox-data.mjs reads this table and checks the WASM build.
    const PINNED: [(&str, &str); 4] = [
        ("calm", "104bdd341cb92e35"),
        ("bad", "bb75e71d708085a0"),
        ("herd", "11f0cc2310f90454"),
        ("hostile", "a17d1bca177f02b3"),
    ];

    #[test]
    fn seed_one_replays_to_the_pinned_hashes() {
        for (key, want) in PINNED {
            let p = profiles().into_iter().find(|(k, ..)| *k == key).unwrap().2;
            assert_eq!(simulate(&p, 1, Arm::Seikika).hash, want, "{key}");
        }
    }

    #[test]
    fn seikika_holds_every_invariant_under_every_profile() {
        for (key, _, p) in profiles() {
            for seed in 1..=6 {
                let r = run(&p, seed);
                for inv in &r.invariants {
                    assert!(
                        inv.seikika_holds,
                        "{key} seed {seed}: {} = {}",
                        inv.name, inv.seikika
                    );
                }
                assert!(r.seikika.requests > 0);
            }
        }
    }
}
