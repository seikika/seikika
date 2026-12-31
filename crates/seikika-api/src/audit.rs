//! Who did what, and with what result (docs/design/audit-log.md): one event for each change that
//! somebody asked for and each request that was refused.
//!
//! [`layer`] sees every request, and the route decides what is recorded, so a handler cannot forget
//! to. A route that changes something and is not named in [`rule`] is recorded as `change`. Handlers
//! only add what the request alone does not say, with [`note`].
//!
//! What was done, or may have been, is stored at once and as an event of its own. Refusals are
//! gathered for a few seconds, alike ones as one event, so that a flood of them neither fills the log
//! nor slows the portal.

use crate::state::AppState;
use axum::RequestExt;
use axum::extract::{MatchedPath, RawPathParams, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use futures_util::future::{BoxFuture, FutureExt};
use seikika_store::audit::{Actor, Event, Outcome, plain, timestamp};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

pub(crate) mod reads;

/// Days kept when the manifest does not say.
const DAYS_KEPT: u16 = 400;
/// How often refusals are stored.
const EVERY: Duration = Duration::from_secs(10);
/// How long after the database took nothing it is tried again.
const AGAIN: Duration = Duration::from_secs(1);
/// How long a change waits until its event is stored. It has happened by then, so it is answered.
const STORED: Duration = Duration::from_secs(2);
/// How long an instance that stops waits for its last events.
const LAST: Duration = Duration::from_secs(5);
/// How many events wait for the writer. More than that are printed and not stored.
const QUEUE: usize = 4096;
/// How many events wait for a database that is out of reach.
const KEPT: usize = 10_000;
/// How many events are stored at once.
const PART: usize = 500;
/// How many different refusals of one person, or of everybody unknown, are told apart each time.
const EACH: usize = 20;
/// How many different refusals of everybody are told apart each time.
const ALL: usize = 200;
/// How long reading the log is one event for one reader.
const READING: Duration = Duration::from_secs(3600);
/// How many read the log at once. Each needs a connection, for seconds if the log is large.
const READERS: usize = 2;
/// How often old events are removed.
const EXPIRE: Duration = Duration::from_secs(3600);
/// How many addresses of `X-Forwarded-For` are kept: the last ones, which the nearest proxies added.
const FORWARDED: usize = 5;
/// Why an event stands for refusals that were not told apart.
const MANY: &str = "too-many-to-list";

/// The address of the client, on every request of its connection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Peer(pub IpAddr);

/// The code of a problem document, on the response that has it as its body.
#[derive(Debug, Clone)]
pub(crate) struct Code(pub String);

/// On an answer that something does not exist, which may also mean that the caller may not see it.
/// A handler cannot say which here without telling the caller in how long it takes, so the writer
/// finds out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Missing {
    /// The entity with this id.
    Entity(String),
    /// Something else, and whether it is there.
    Other(bool),
}

/// What handlers know about a request.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    actor: Option<Actor>,
    pub target: Option<String>,
    /// Why it did not work, for an answer that is no problem document.
    pub reason: Option<&'static str>,
    /// What it was, if the route does not say.
    pub event: Option<&'static str>,
    /// Nothing was asked for, so there is nothing to record.
    pub nothing: bool,
    address: Option<String>,
    detail: serde_json::Map<String, Value>,
    /// What was refused within an answer that is none itself.
    within: Vec<Within>,
}

/// One of several reads in a request, which was refused or found nothing.
#[derive(Debug, Clone, PartialEq)]
struct Within {
    operation: Option<String>,
    outcome: Outcome,
    code: Option<String>,
    missing: Option<Missing>,
}

/// Note that a part of the request was answered with `problem`, though the request itself was not. A
/// read that starts again because the catalog changed may say so twice.
pub(crate) fn refused_within(operation: Option<String>, problem: &Response) {
    let part = Within {
        operation,
        outcome: outcome(problem.status()),
        code: problem.extensions().get::<Code>().map(|c| c.0.clone()),
        missing: problem.extensions().get().cloned(),
    };
    if part.outcome == Outcome::Refused || part.missing.is_some() {
        note(|n| {
            if !n.within.contains(&part) {
                n.within.push(part);
            }
        });
    }
}

impl Notes {
    /// Add a name or a number. Never a value that somebody entered: the log has other readers.
    pub fn detail(&mut self, name: &str, value: impl Into<Value>) {
        self.detail.insert(name.to_owned(), value.into());
    }
}

tokio::task_local! {
    static NOTES: Arc<Mutex<Notes>>;
}

/// Add to the event of the current request. Outside a request this does nothing.
pub(crate) fn note(add: impl FnOnce(&mut Notes)) {
    let _ = NOTES.try_with(|notes| add(&mut notes.lock().unwrap_or_else(PoisonError::into_inner)));
}

/// Note which access token a request carries, before it is known to be good.
pub(crate) fn presented(headers: &HeaderMap) {
    let bearer = headers.get(header::AUTHORIZATION);
    let token = bearer
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if let Some(id) = token.and_then(seikika_authz::authn::pat_id) {
        note(|n| {
            n.actor = Some(Actor {
                method: "pat".into(),
                credential: Some(id),
                ..Actor::default()
            });
        });
    }
}

/// Note who sent the request, as their credential names them.
pub(crate) fn identified(id: &seikika_authz::authn::Identity) {
    note(|n| {
        let actor = n.actor.get_or_insert_default();
        actor.method = id.method.into();
        // A token that came along and was not what they were let in with proves nothing.
        if id.method != "pat" {
            actor.credential = None;
        }
        actor.subject = Some(id.subject.clone());
    });
}

/// Note which catalog user that is.
pub(crate) fn mapped(user: &str) {
    note(|n| n.actor.get_or_insert_default().user = Some(user.to_owned()));
}

/// What a route is called in the log, and whether everything it answers is recorded or only what it
/// refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rule {
    event: &'static str,
    always: bool,
}

/// The routes that change something, their events, and whether to record all of them.
const CHANGES: &[(&str, &str, bool)] = &[
    ("/auth/logout", "sign-out", true),
    ("/v1/actions/{name}/runs", "action.run", true),
    ("/v1/actions/{name}/previews", "action.preview", false),
    ("/v1/runs/{id}/approvals", "run.decide", true),
    ("/v1/runs/{id}/cancel", "run.cancel", true),
    ("/v1/runs/{id}/verify", "run.verify", true),
    ("/v1/entities/{id}/native/{field}", "field.write", true),
    ("/v1/entities/{id}/refresh", "entity.refresh", true),
    ("/v1/connectors/{name}/resync", "connector.resync", true),
    ("/v1/rebellion", "decision.record", true),
    ("/v1/announcements", "announcement.send", true),
    ("/v1/announcements/{id}", "announcement.withdraw", true),
    ("/v1/plans", "plan.compare", true),
    // Connectors send records all the time, and each record keeps where it came from.
    ("/v1/ingest", "ingest", false),
    // Nothing in it changes anything: it is how the portal's pages read.
    ("/v1/graphql", "read", false),
    // Each tool call is a request of its own.
    ("/mcp", "mcp", false),
    // A person's own inbox.
    ("/v1/notifications/read", "notifications.change", false),
    ("/v1/notifications/settings", "notifications.change", false),
];

fn rule(method: &Method, route: &str) -> Rule {
    let reads = matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
    let (event, always) = match route {
        _ if route.starts_with("/x/") => ("surface.open", false),
        "/auth/callback" => ("sign-in", true),
        "/v1/audit" => ("audit.read", true),
        _ if reads => ("read", false),
        _ => {
            let named = CHANGES.iter().find(|(of, ..)| *of == route);
            named.map_or(("change", true), |(_, event, always)| (event, *always))
        }
    };
    Rule { event, always }
}

/// What a request names in its path, as the catalog would.
fn named(route: &str, name: &str) -> String {
    let kind = [
        ("/v1/actions/", "action"),
        ("/v1/connectors/", "connector"),
        ("/v1/scorecards/", "scorecard"),
        ("/v1/views/scorecard/", "scorecard"),
        ("/v1/campaigns/", "campaign"),
        ("/v1/views/campaign/", "campaign"),
        ("/v1/collections/", "collection"),
        ("/x/", "surface"),
    ];
    let kind = kind.iter().find(|(start, _)| route.starts_with(start));
    kind.map_or_else(|| name.to_owned(), |(_, kind)| format!("{kind}:{name}"))
}

/// The addresses that `X-Forwarded-For` names. The rest of it is whatever a caller wrote.
fn forwarded(headers: &HeaderMap) -> Option<String> {
    let lines = headers.get_all("x-forwarded-for").iter();
    let lines: Vec<_> = lines
        .map(|line| String::from_utf8_lossy(line.as_bytes()))
        .collect();
    let all: Vec<&str> = lines.iter().flat_map(|line| line.split(',')).collect();
    let last = all.iter().skip(all.len().saturating_sub(FORWARDED));
    let last = last.map(|entry| {
        let entry = entry.trim();
        let address = entry.parse::<IpAddr>().is_ok() || entry.parse::<SocketAddr>().is_ok();
        if address { entry } else { "invalid" }
    });
    let last: Vec<&str> = last.collect();
    (!last.is_empty()).then(|| last.join(", "))
}

/// A request that has not been answered yet. Dropped before that, its caller has left.
struct Pending {
    log: Arc<Log>,
    rule: Rule,
    notes: Arc<Mutex<Notes>>,
    request: seikika_store::audit::Request,
    /// Whether it carries an `Authorization` header.
    credential: bool,
    answered: bool,
}

impl Pending {
    fn event(&self, outcome: Outcome) -> Event {
        let mut notes = self.notes.lock().unwrap_or_else(PoisonError::into_inner);
        let mut event = Event::new(notes.event.unwrap_or(self.rule.event), outcome);
        event.actor = notes.actor.take();
        event.target = notes.target.take();
        event.reason = notes.reason.map(str::to_owned);
        event.detail = std::mem::take(&mut notes.detail);
        event.request = Some(self.request.clone());
        event
    }

    /// Whether nothing was tried, so that there is nothing to record.
    fn idle(&self, answer: &Response, code: Option<&str>, always: bool) -> bool {
        // The surface itself answered.
        let theirs = self.rule.event == "surface.open" && !always && code.is_none();
        // A page that is opened before signing in, or after the session has ended, is no attempt.
        let opened = matches!(self.rule.event, "read" | "surface.open") && !always;
        let unsigned = code == Some("unauthenticated") && opened && !self.credential;
        // The route has no such method.
        theirs || unsigned || answer.status() == StatusCode::METHOD_NOT_ALLOWED
    }

    /// Record what was refused within the request.
    fn parts(&self) {
        let parts = {
            let mut notes = self.notes.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut notes.within)
        };
        for part in parts {
            let mut event = Event::new(self.rule.event, part.outcome);
            {
                let notes = self.notes.lock().unwrap_or_else(PoisonError::into_inner);
                event.actor.clone_from(&notes.actor);
                event.detail.clone_from(&notes.detail);
            }
            event.request = Some(self.request.clone());
            event.reason = part.code;
            let operation = part
                .operation
                .map(|name| ("operation".to_owned(), name.into()));
            event.detail.extend(operation);
            self.log.send(event, part.missing, false, false, None);
        }
    }

    /// Record what came of the request. What to wait for is returned if it changed something.
    fn answered(mut self, answer: &Response) -> Option<oneshot::Receiver<()>> {
        self.answered = true;
        self.parts();
        let status = answer.status();
        let code = answer.extensions().get::<Code>().map(|c| c.0.as_str());
        let missing = answer.extensions().get::<Missing>();
        let (always, nothing) = {
            let notes = self.notes.lock().unwrap_or_else(PoisonError::into_inner);
            (self.rule.always || notes.event.is_some(), notes.nothing)
        };
        if nothing || self.idle(answer, code, always) {
            return None;
        }
        let outcome = outcome(status);
        if !always && outcome != Outcome::Refused && missing.is_none() {
            return None;
        }
        let mut event = self.event(outcome);
        if outcome == Outcome::Success {
            return self.log.succeeded(event);
        }
        event.reason = event.reason.or_else(|| code.map(str::to_owned));
        event.reason = event
            .reason
            .or_else(|| Some(format!("http-{}", status.as_u16())));
        // The portal cannot say how far it came, so it may have happened.
        let apart = always && status.is_server_error() && known(&event);
        self.log.send(event, missing.cloned(), always, apart, None);
        None
    }
}

/// Whether a catalog user did it, who was signed in by then.
fn known(event: &Event) -> bool {
    event
        .actor
        .as_ref()
        .is_some_and(|actor| actor.user.is_some())
}

/// What came of a request that was answered with this status.
fn outcome(status: StatusCode) -> Outcome {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Outcome::Refused,
        s if s.is_success() || s.is_redirection() => Outcome::Success,
        _ => Outcome::Failed,
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if !self.answered && self.rule.always {
            let event = self.event(Outcome::Unknown);
            // Before somebody was signed in nothing can have happened.
            let apart = known(&event);
            self.log.send(event, None, true, apart, None);
        }
    }
}

/// Axum middleware: records the request if [`rule`] and its answer say so.
pub(crate) async fn layer(
    State(s): State<Arc<AppState>>,
    mut req: Request,
    next: Next,
) -> Response {
    // Without a route there is only a file of the portal's pages, or nothing.
    let Some(route) = req.extensions().get::<MatchedPath>() else {
        return next.run(req).await;
    };
    let route = route.as_str().to_owned();
    let rule = rule(req.method(), &route);
    let mut notes = Notes::default();
    if let Ok(params) = req.extract_parts::<RawPathParams>().await
        && let Some((_, first)) = params.iter().next()
    {
        notes.target = Some(named(&route, first));
    }
    // A tool call over MCP makes requests of its own, which come from where the call did.
    let outer = NOTES.try_with(|notes| {
        let notes = notes.lock().unwrap_or_else(PoisonError::into_inner);
        notes.address.clone()
    });
    let peer = req
        .extensions()
        .get::<Peer>()
        .map(|peer| peer.0.to_string());
    notes.address = peer.or_else(|| outer.ok().flatten());
    let via = req.extensions().get::<crate::actions::Via>();
    let request = seikika_store::audit::Request {
        method: req.method().as_str().to_owned(),
        via: via.map_or("api", |via| via.0).to_owned(),
        address: notes.address.clone(),
        forwarded_for: forwarded(req.headers()),
        trace_id: seikika_telemetry::current_trace_id(),
        route,
    };
    let notes = Arc::new(Mutex::new(notes));
    let pending = Pending {
        log: s.audit.clone(),
        rule,
        notes: notes.clone(),
        request,
        credential: req.headers().contains_key(header::AUTHORIZATION),
        answered: false,
    };
    let answer = NOTES.scope(notes, next.run(req)).await;
    if let Some(stored) = pending.answered(&answer) {
        let _ = tokio::time::timeout(STORED, stored).await;
    }
    answer
}

/// What the writer is told.
enum Sent {
    Event {
        event: Box<Event>,
        missing: Option<Missing>,
        /// Whether it is recorded also when it is no refusal.
        always: bool,
        /// Whether it is an event of its own, however many there are.
        apart: bool,
        /// Told once the writer has tried to store it.
        stored: Option<oneshot::Sender<()>>,
    },
    /// Store everything now.
    All(oneshot::Sender<()>),
}

/// The way from a request to the log.
pub(crate) struct Log {
    sender: mpsc::Sender<Sent>,
    /// Held by the writer, which starts again after a panic and goes on from here.
    kept: tokio::sync::Mutex<Kept>,
    writing: AtomicBool,
    /// Events that found no place in the queue, which the writer has yet to count.
    overflown: AtomicU64,
    /// Who read the log lately.
    readers: Mutex<HashMap<String, Instant>>,
    /// Held by those who read the log, so that they leave the other connections to the portal.
    pub(crate) reading: Arc<tokio::sync::Semaphore>,
}

/// What the writer has not stored yet.
struct Kept {
    receiver: mpsc::Receiver<Sent>,
    /// Events that may come often, by what makes them alike.
    alike: HashMap<String, Event>,
    /// How many different ones each actor has among them.
    each: HashMap<Option<String>, usize>,
    /// Events to store, the oldest first, and who waits for each.
    unstored: VecDeque<(Event, Option<oneshot::Sender<()>>)>,
    /// How many of these are being stored now.
    storing: usize,
    /// Whether the last attempt to store them failed.
    failing: bool,
    /// How many events the log does not say yet that it lacks.
    lost: u64,
}

impl Default for Log {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel(QUEUE);
        Self {
            sender,
            kept: tokio::sync::Mutex::new(Kept {
                receiver,
                alike: HashMap::new(),
                each: HashMap::new(),
                unstored: VecDeque::new(),
                storing: 0,
                failing: false,
                lost: 0,
            }),
            writing: AtomicBool::new(false),
            overflown: AtomicU64::new(0),
            readers: Mutex::default(),
            reading: Arc::new(tokio::sync::Semaphore::new(READERS)),
        }
    }
}

impl Log {
    fn writes(&self) -> bool {
        self.writing.load(Ordering::Relaxed)
    }

    /// Whether this is the reader's first read in a while.
    fn newly_reads(&self, who: Option<&str>) -> bool {
        let mut readers = self.readers.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        readers.retain(|_, at| now.duration_since(*at) < READING);
        let who = who.unwrap_or_default().to_owned();
        readers.insert(who, now).is_none()
    }

    /// Record something that was done. What to wait for is returned while a writer runs.
    fn succeeded(&self, event: Event) -> Option<oneshot::Receiver<()>> {
        if event.event == "audit.read" && !self.newly_reads(event.who().as_deref()) {
            return None;
        }
        let (stored, wait) = oneshot::channel();
        let wait = self.writes().then_some(wait);
        self.send(event, None, true, true, Some(stored));
        wait
    }

    fn send(
        &self,
        event: Event,
        missing: Option<Missing>,
        always: bool,
        apart: bool,
        stored: Option<oneshot::Sender<()>>,
    ) {
        let event = Box::new(event.bounded());
        let sent = Sent::Event {
            event,
            missing,
            always,
            apart,
            stored,
        };
        if let Err(
            mpsc::error::TrySendError::Full(Sent::Event { event, .. })
            | mpsc::error::TrySendError::Closed(Sent::Event { event, .. }),
        ) = self.sender.try_send(sent)
        {
            print(&event);
            self.overflown.fetch_add(event.count, Ordering::Relaxed);
            seikika_telemetry::catalog::record_audit_lost(event.count);
        }
    }

    /// Record something that no request did.
    pub(crate) fn record(&self, event: Event) {
        self.send(event, None, true, true, None);
    }

    /// Record that a run ended.
    pub(crate) fn finished(&self, run: &seikika_exec::run::Run) {
        // Who cancelled or rejected a run has an event of their own.
        if !run.is_terminal() || matches!(run.state.as_str(), "cancelled" | "rejected") {
            return;
        }
        let outcome = match run.state.as_str() {
            "succeeded" => Outcome::Success,
            // It ended, and nothing checked what it did.
            "unverified" => Outcome::Unknown,
            _ => Outcome::Failed,
        };
        let mut event = Event::new("run.finish", outcome);
        event.actor = Some(Actor {
            user: Some(run.requested_by.clone()),
            method: "portal".into(),
            ..Actor::default()
        });
        event.target = Some(run.id.clone());
        for (name, value) in [
            ("action", &run.action),
            ("entity", &run.entity),
            ("state", &run.state),
        ] {
            event.detail.insert(name.into(), value.as_str().into());
        }
        self.record(event);
    }
}

/// Write the event to the server's own output, whence it can go to where other logs are kept.
pub(crate) fn print(event: &Event) {
    let record = serde_json::to_string(event).unwrap_or_default();
    tracing::info!(
        target: seikika_telemetry::AUDIT,
        event = event.event,
        outcome = event.outcome.name(),
        record,
        "audit"
    );
}

/// Days this portal keeps; 0 stores nothing.
pub(crate) fn days(s: &AppState) -> u16 {
    let audit = s.manifest.audit.as_ref();
    audit.and_then(|a| a.days).unwrap_or(DAYS_KEPT)
}

/// The database that keeps this portal's log, if it keeps one.
pub(crate) fn database(s: &AppState) -> Option<&seikika_store::PgStore> {
    s.pg.as_ref().filter(|_| days(s) > 0)
}

impl Kept {
    /// Take what a request sent.
    fn take(
        &mut self,
        s: &AppState,
        mut event: Event,
        missing: Option<Missing>,
        always: bool,
        apart: bool,
        stored: Option<oneshot::Sender<()>>,
    ) {
        if let Some(missing) = missing {
            let there = match missing {
                Missing::Other(there) => there,
                Missing::Entity(id) => {
                    let snapshot = s.snapshot();
                    event.target = Some(plain(&id));
                    snapshot.is_some_and(|p| p.derived.entities.contains_key(&id))
                }
            };
            if there {
                event.outcome = Outcome::Refused;
                event.reason = Some("hidden".into());
            } else if !always {
                return;
            }
        }
        if apart && event.outcome != Outcome::Refused {
            print(&event);
            self.unstored.push_back((event, stored));
        } else {
            self.gather(event);
        }
    }

    /// Count an event with those alike, or with all others when there are too many different ones.
    fn gather(&mut self, event: Event) {
        let key = |event: &Event| {
            let mut alike = event.clone();
            (alike.id, alike.at) = Default::default();
            if let Some(request) = &mut alike.request {
                request.trace_id = None;
                // The caller writes this one, and could make each event another.
                request.forwarded_for = None;
            }
            serde_json::to_string(&alike).unwrap_or_default()
        };
        if self.count(&key(&event), &event) {
            return;
        }
        let who = event.who();
        let theirs = self.each.get(&who).copied().unwrap_or(0);
        if theirs < EACH && self.alike.len() < ALL {
            *self.each.entry(who).or_default() += 1;
            self.alike.insert(key(&event), event);
            return;
        }
        let mut rest = Event {
            reason: Some(MANY.into()),
            target: None,
            request: None,
            detail: Default::default(),
            ..event
        };
        if theirs < EACH || rest.who().is_none() {
            rest.actor = None;
        }
        let key = key(&rest);
        if !self.count(&key, &rest) {
            self.alike.insert(key, rest);
        }
    }

    fn count(&mut self, key: &str, event: &Event) -> bool {
        let Some(first) = self.alike.get_mut(key) else {
            return false;
        };
        first.count += 1;
        first.last_at = Some(event.at.clone());
        true
    }

    /// Let go of what was gathered.
    fn settle(&mut self) {
        let mut gathered: Vec<Event> = self.alike.drain().map(|(_, event)| event).collect();
        gathered.sort_by(|a, b| a.id.cmp(&b.id));
        gathered.iter().for_each(print);
        self.unstored
            .extend(gathered.into_iter().map(|event| (event, None)));
        self.each.clear();
    }

    /// Drop the oldest events beyond those that are kept for a database out of reach.
    fn limit(&mut self) {
        let over = self.unstored.len().saturating_sub(self.storing + KEPT);
        if over > 0 {
            // They were printed, so they are lost only for those who read the database.
            let gone = self.unstored.drain(self.storing..self.storing + over);
            let gone = gone.map(|(event, _)| event.count).sum();
            self.lose(gone);
        }
    }

    fn lose(&mut self, events: u64) {
        self.lost += events;
        seikika_telemetry::catalog::record_audit_lost(events);
    }

    /// Tell everybody who waits that it takes longer.
    fn release(&mut self) {
        self.unstored
            .iter_mut()
            .for_each(|(_, waits)| *waits = None);
    }

    /// Begin to store the oldest events, and how many are missing. Events keep coming meanwhile.
    fn store(&mut self, pg: &seikika_store::PgStore) -> BoxFuture<'static, Attempt> {
        self.storing = PART.min(self.unstored.len());
        let part = self.unstored.iter().take(self.storing);
        let part: Vec<Event> = part.map(|(event, _)| event.clone()).collect();
        let gap = (self.lost > 0).then(|| {
            let mut gap = Event::new("audit.gap", Outcome::Failed);
            gap.count = self.lost;
            gap.last_at = Some(timestamp());
            gap
        });
        let pg = pg.clone();
        async move {
            let store = async {
                let refused = match part.is_empty() {
                    true => 0,
                    false => pg.add_audit(&part).await?,
                };
                let told = match &gap {
                    Some(gap) if pg.add_audit(std::slice::from_ref(gap)).await? == 0 => {
                        print(gap);
                        gap.count
                    }
                    _ => 0,
                };
                Ok(Stored { refused, told })
            };
            pg.in_reach(store).await
        }
        .boxed()
    }

    /// Go on from what came of [`Self::store`]. Returns whether to try again only later.
    fn went(&mut self, attempt: Attempt) -> bool {
        let part = std::mem::take(&mut self.storing);
        match attempt {
            Ok(Stored { refused, told }) => {
                if std::mem::take(&mut self.failing) {
                    tracing::info!("audit events are stored again");
                }
                self.unstored.drain(..part);
                self.lost -= told;
                if refused > 0 {
                    tracing::warn!(refused, "the database refuses audit events");
                    self.lose(refused);
                }
                self.lost > 0
            }
            Err(error) => {
                // It is tried every second, and said once.
                if !std::mem::replace(&mut self.failing, true) {
                    let waiting = self.unstored.len();
                    tracing::warn!(%error, waiting, "audit events cannot be stored; trying again");
                }
                true
            }
        }
    }
}

/// What came of storing events.
struct Stored {
    /// How many the database does not take.
    refused: u64,
    /// How many are missing, as the log now says.
    told: u64,
}

type Attempt = Result<Stored, seikika_store::StoreError>;

/// Store events as they come, for as long as the server runs.
pub(crate) async fn write_loop(s: Arc<AppState>) {
    let mut kept = s.audit.kept.lock().await;
    kept.storing = 0;
    s.audit.writing.store(true, Ordering::Relaxed);
    let mut due = Instant::now() + EVERY;
    let mut again = None;
    let mut attempt: Option<BoxFuture<'static, Attempt>> = None;
    let mut last: Option<oneshot::Sender<()>> = None;
    loop {
        let mut next = tokio::select! {
            sent = kept.receiver.recv() => sent,
            came = async { attempt.as_mut().expect("polled only if there is one").await },
                if attempt.is_some() => {
                attempt = None;
                again = kept.went(came).then(|| Instant::now() + AGAIN);
                None
            }
            () = tokio::time::sleep_until(again.unwrap_or(due).min(due)) => None,
        };
        let mut taken = 0;
        while let Some(sent) = next {
            taken += 1;
            match sent {
                Sent::Event {
                    event,
                    missing,
                    always,
                    apart,
                    stored,
                } => kept.take(&s, *event, missing, always, apart, stored),
                Sent::All(done) => last = Some(done),
            }
            next = match taken < PART {
                true => kept.receiver.try_recv().ok(),
                false => None,
            };
        }
        if Instant::now() >= due || last.is_some() {
            kept.settle();
            due = Instant::now() + EVERY;
        }
        kept.lost += s.audit.overflown.swap(0, Ordering::Relaxed);
        let Some(pg) = database(&s) else {
            (kept.lost, last) = (0, None);
            kept.unstored.clear();
            continue;
        };
        kept.limit();
        again = again.filter(|again| Instant::now() < *again);
        if again.is_some() {
            kept.release();
        } else if attempt.is_none() && (!kept.unstored.is_empty() || kept.lost > 0) {
            attempt = Some(kept.store(pg));
        }
        if kept.unstored.is_empty() {
            // Whoever waited may have left.
            last.take().map(|done| done.send(()));
        }
    }
}

/// Store what is still waiting, before the server ends.
pub(crate) async fn finish(s: &AppState) {
    let (done, stored) = oneshot::channel();
    let ask = async {
        if s.audit.sender.send(Sent::All(done)).await.is_ok() {
            let _ = stored.await;
        }
    };
    if s.audit.writes() && tokio::time::timeout(LAST, ask).await.is_err() {
        tracing::warn!("the last audit events may not be stored");
    }
}

/// Remove events once they are older than the portal keeps them. A portal that keeps none removes
/// those that it has, once its policy is the one that the database serves.
pub(crate) async fn expiry_loop(s: Arc<AppState>) {
    let Some(pg) = &s.pg else {
        return;
    };
    loop {
        // An instance that has just started has yet to publish its policy.
        if s.snapshot().is_none() {
            tokio::time::sleep(AGAIN).await;
            continue;
        }
        match pg.expire_audit(days(&s), &s.manifest_hash).await {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed old audit events"),
            Err(error) => tracing::warn!(%error, "could not remove old audit events"),
        }
        tokio::time::sleep(EXPIRE).await;
    }
}

#[cfg(test)]
mod tests;
