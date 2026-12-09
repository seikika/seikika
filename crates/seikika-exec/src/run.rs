//! The run lifecycle (docs/design/action-runs.md §2, docs/v1-spec.md §6.6), shared by a repo
//! portal's `seikika run` and the server:
//!
//! ```text
//! previewed → [awaiting_approval → approved] → dispatched → running → verifying → succeeded
//!                                         ↘ proposed (a change under review) ↗
//!                                         ↘ failed | unverified | cancelled | rejected
//! ```
//!
//! **Done means observed:** a run with `expect` succeeds only when its postcondition holds over
//! facts re-read after the executor finished (P9). Without `expect` it ends `unverified`.

use crate::executor::{Context, Executor, Outcome, Rechecked};
use seikika_connect::hub::rfc3339;
use seikika_model::manifest::{Action, Expect};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Confirm tokens are valid for ten minutes (docs/v1-spec.md §6.6).
pub use crate::decision::TOKEN_TTL_SECS;

/// Return seconds since the Unix epoch, or zero if the system clock predates it.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update([0]);
    }
    hex(&h.finalize())
}

/// One durable action record per confirmation, including file-backed admission.
pub fn confirmation_run_id(token: &str) -> String {
    format!("run_{}", sha(&["confirmation", token]))
}

/// A run, approval or worktree id: `<prefix>_<time><counter>` in base 36.
pub fn new_id(prefix: &str) -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let n = N.fetch_add(1, Ordering::Relaxed) ^ u64::from(std::process::id());
    let mut x = nanos.wrapping_mul(31).wrapping_add(n);
    let mut s = String::new();
    while x > 0 {
        let d = (x % 36) as u8;
        s.push(char::from(if d < 10 { b'0' + d } else { b'a' + d - 10 }));
        x /= 36;
    }
    format!("{prefix}_{}", s.chars().rev().collect::<String>())
}

/// The manifest hash of an action's definition: a run records which version it ran.
pub fn action_version(action: &Action) -> String {
    let s = serde_json::to_string(action).unwrap_or_default();
    format!("sha256:{}", &sha(&[&s])[..16])
}

/// The digest of the facts a preview read: the entity and its context lookups. A resync that
/// leaves them alone does not stale a token.
pub fn basis(entity: &Value, related: &Map<String, Value>) -> String {
    sha(&[
        &entity.to_string(),
        &Value::Object(related.clone()).to_string(),
    ])[..16]
        .to_owned()
}

/// The digest of an executor's `plan`, which the confirm token covers with the facts.
pub fn digest(text: &str) -> String {
    sha(&[text])[..16].to_owned()
}

/// What a confirm token is bound to: the preview a person saw, who saw it, and on what.
#[derive(Clone, Copy)]
pub struct Confirmed<'a> {
    pub version: &'a str,
    pub inputs: &'a Map<String, Value>,
    pub effects: &'a [Value],
    pub basis: &'a str,
    pub actor: &'a str,
    pub entity: &'a str,
}

/// `ct_<issued>_<nonce>_<hash>`: stateless, so a repo portal's preview and run can be two
/// commands. A server also spends each token once, so each preview gets a fresh nonce.
pub fn confirm_token(c: &Confirmed<'_>, issued: u64) -> String {
    let mut nonce = [0u8; 6];
    aws_lc_rs::rand::fill(&mut nonce).expect("system random");
    token_for(c, issued, &hex(&nonce))
}

fn token_for(c: &Confirmed<'_>, issued: u64, nonce: &str) -> String {
    let h = sha(&[
        c.version,
        &Value::Object(c.inputs.clone()).to_string(),
        &Value::Array(c.effects.to_vec()).to_string(),
        c.basis,
        c.actor,
        c.entity,
        &issued.to_string(),
        nonce,
    ]);
    format!("ct_{issued}_{nonce}_{}", &h[..24])
}

/// Why a token does not confirm this preview.
#[derive(Debug, PartialEq, Eq)]
pub enum TokenError {
    Malformed,
    Expired,
    Stale,
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TokenError::Malformed => "confirm token is malformed: pass the token a preview returned",
            TokenError::Expired => "confirm token expired (tokens last 10 minutes): preview again",
            TokenError::Stale => {
                "preview_stale: the inputs, effects or facts changed since that preview; preview again and confirm the new token"
            }
        })
    }
}

/// When `token` was issued, if it is shaped like a confirm token.
pub fn token_issued(token: &str) -> Option<u64> {
    token_parts(token).map(|(issued, _)| issued)
}

fn token_parts(token: &str) -> Option<(u64, &str)> {
    let mut parts = token.splitn(4, '_');
    let (Some("ct"), Some(issued), Some(nonce), Some(_)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    Some((issued.parse().ok()?, nonce))
}

/// Check `token` against the preview as it is now (P10), for the same person and entity.
pub fn check_token(token: &str, c: &Confirmed<'_>) -> Result<(), TokenError> {
    let (issued, nonce) = token_parts(token).ok_or(TokenError::Malformed)?;
    let now = now_secs();
    match crate::decision::token_time(issued, now) {
        crate::decision::TokenTime::Future => return Err(TokenError::Malformed),
        crate::decision::TokenTime::Expired => return Err(TokenError::Expired),
        crate::decision::TokenTime::Valid => {}
    }
    if token_for(c, issued, nonce) != token {
        return Err(TokenError::Stale);
    }
    Ok(())
}

/// How long a run with no postcondition waits on a review or a workflow before it times out.
pub const UNOBSERVED_WITHIN: &str = "7d";

/// `30s`, `2m`, `1h`, `7d`.
pub fn parse_within(s: &str) -> Duration {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()));
    let n: u64 = num.parse().unwrap_or(120);
    Duration::from_secs(match unit {
        "s" | "" => n,
        "m" => n * 60,
        "h" => n * 3600,
        "d" => n * 86_400,
        _ => 120,
    })
}

/// One timestamped lifecycle event, optionally attributed to a person and accompanied by a note.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub at: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Approval requirements and decisions recorded for a run.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Approval {
    pub required: bool,
    pub approvers: Vec<Value>,
    /// The people who approved, in order.
    #[serde(default)]
    pub approved_by: Vec<String>,
    /// Which approver entry each approval met.
    #[serde(default)]
    pub satisfied: Vec<Satisfied>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_by: Option<String>,
}

/// One approval: the approver entry it met (`user:ann|user:bob`, `group:sre`) and who gave it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Satisfied {
    pub approver: String,
    pub by: String,
}

/// One run: its request, every state it passed through, and what was observed at the end.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Run {
    pub id: String,
    pub action: String,
    pub action_version: String,
    pub entity: String,
    pub inputs: Map<String, Value>,
    pub requested_by: String,
    /// `cli`, `api`, `mcp`, or `parent:<run id>` for a federated dispatch.
    pub via: String,
    pub portal: String,
    pub executor: String,
    pub snapshot: String,
    pub effects: Vec<Value>,
    pub approval: Approval,
    pub state: String,
    pub events: Vec<Event>,
    pub outputs: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub progress: Vec<Value>,
    /// Epoch seconds by which verification must succeed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<u64>,
    /// The postcondition already held when the run was previewed, so observing it later does not
    /// show this run's effect.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held_before: bool,
}

/// States in which a run has finished and cannot accept another approval.
pub const TERMINAL: &[&str] = &[
    "succeeded",
    "failed",
    "timed_out",
    "unverified",
    "cancelled",
    "rejected",
];

impl Run {
    /// Return whether the run is in a terminal state.
    pub fn is_terminal(&self) -> bool {
        TERMINAL.contains(&self.state.as_str())
    }

    /// Change the run state and append the corresponding event.
    pub fn set(&mut self, state: &str, by: Option<&str>, note: Option<String>) {
        self.state = state.into();
        self.events.push(Event {
            at: rfc3339(now_secs()),
            state: state.into(),
            by: by.map(str::to_owned),
            note,
        });
    }

    /// Record an error and transition the run to `failed`.
    pub fn fail(&mut self, error: impl Into<String>) {
        let e = error.into();
        self.error = Some(e.clone());
        self.set("failed", None, Some(e));
    }

    /// Records a refused approval or rejection in the run's events without changing its state,
    /// and returns the reason. A run that has ended records nothing more.
    pub fn refuse(&mut self, who: &str, why: String) -> String {
        if !self.is_terminal() {
            self.events.push(Event {
                at: rfc3339(now_secs()),
                state: "approval_refused".into(),
                by: Some(who.into()),
                note: Some(why.clone()),
            });
        }
        why
    }

    /// Record an approval; `true` once every approver has approved. Approvers are groups, users,
    /// or `a|b|…`, satisfied by any one of them; `member_of` says whether `who` is in a group.
    /// Each person approves once, so two approver entries take two people; principals compare
    /// without regard to case. A refusal is recorded in the events. The final approval moves
    /// the run to `approved` using the same event that records the approver.
    pub fn approve(&mut self, who: &str, member_of: impl Fn(&str) -> bool) -> Result<bool, String> {
        if self.state != "awaiting_approval" {
            return Err(format!(
                "run {} is {}, not awaiting_approval",
                self.id, self.state
            ));
        }
        if !who.starts_with("user:") || who.len() == "user:".len() {
            return Err(self.refuse(
                who,
                format!("{who} is not a person; only a user:<id> approves"),
            ));
        }
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        if same(who, &self.requested_by) {
            return Err(self.refuse(who, "a requester cannot approve their own run".into()));
        }
        if self.approval.approved_by.iter().any(|w| same(w, who)) {
            let why = format!(
                "{who} has already approved run {}; another approver must approve the rest",
                self.id
            );
            return Err(self.refuse(who, why));
        }
        let pending: Vec<String> = self.pending_approvers();
        let Some(which) = pending.iter().find(|a| {
            same(a, who) || member_of(a) || a.split('|').any(|p| same(p, who) || member_of(p))
        }) else {
            let why = format!("{who} is not one of the pending approvers {pending:?}");
            return Err(self.refuse(who, why));
        };
        let which = which.clone();
        self.approval.approved_by.push(who.into());
        self.approval.satisfied.push(Satisfied {
            approver: which.clone(),
            by: who.into(),
        });
        let done = self.pending_approvers().is_empty();
        if done {
            self.set("approved", Some(who), Some(which));
        } else {
            self.events.push(Event {
                at: rfc3339(now_secs()),
                state: "approved".into(),
                by: Some(who.into()),
                note: Some(which),
            });
        }
        Ok(done)
    }

    /// Return the approver entries not yet satisfied, in their configured order.
    pub fn pending_approvers(&self) -> Vec<String> {
        self.approval
            .approvers
            .iter()
            .filter_map(Value::as_str)
            .filter(|a| !self.approval.satisfied.iter().any(|x| x.approver == *a))
            .map(str::to_owned)
            .collect()
    }
}

/// What verification reads: the entity as it is after a refresh.
pub trait Observer {
    /// Re-read the facts `expect` names and return the entity (fields plus `id`) and the snapshot.
    fn observe(&mut self, run: &Run, expect: &Expect) -> Result<(Value, String), String>;
}

/// What one `expect.refresh` asks its connector to re-read.
#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    /// `ids`: the records with these external ids.
    Ids(Vec<String>),
    /// `selector`: the records whose fields equal these values, as `refresh … selector` takes it.
    Selector(Map<String, Value>),
}

/// The scope of `r` for `run`, evaluated over `entity`, the run's inputs and outputs and
/// `policies`. `ids` is CEL that yields a list of strings. `selector` is one or more
/// `field == expression` joined by `&&`: the field is a record field (a bare name), and the
/// expression is evaluated like `ids`.
///
/// # Errors
///
/// When the expression does not evaluate, a selector is not of that form, or neither is set.
pub fn refresh_scope(
    r: &seikika_model::manifest::Refresh,
    entity: &Value,
    run: &Run,
    policies: &Map<String, Value>,
) -> Result<Scope, String> {
    let eval =
        |src: &str| crate::check::eval(src, entity, &run.inputs, policies, Some(&run.outputs));
    if let Some(ids) = &r.ids {
        let v = eval(ids)?;
        let list = match &v {
            Value::String(s) => vec![s.clone()],
            Value::Array(a) => a
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("ids yields {x}, not a string"))
                })
                .collect::<Result<_, _>>()?,
            other => return Err(format!("ids yields {other}, not a list of strings")),
        };
        return Ok(Scope::Ids(list));
    }
    let src = r
        .selector
        .as_deref()
        .ok_or("expect.refresh names neither ids nor selector")?;
    let mut fields = Map::new();
    for part in conjuncts(src) {
        let (field, expr) = part
            .split_once("==")
            .ok_or_else(|| format!("selector term `{part}` is not `field == expression`"))?;
        let field = field.trim();
        let bare = field
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !bare {
            return Err(format!(
                "selector field `{field}` is not a bare record field name"
            ));
        }
        fields.insert(field.to_owned(), eval(expr.trim())?);
    }
    Ok(Scope::Selector(fields))
}

/// `src` split on the `&&` outside quotes and brackets.
fn conjuncts(src: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut quote, mut start) = (vec![], 0i32, None, 0);
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(_) if c == b'\\' => i += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                b'"' | b'\'' => quote = Some(c),
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b'&' if depth == 0 && b.get(i + 1) == Some(&b'&') => {
                    parts.push(src[start..i].trim());
                    start = i + 2;
                    i += 1;
                }
                _ => {}
            },
        }
        i += 1;
    }
    parts.push(src[start..].trim());
    parts
}

/// Evaluate the postcondition once.
pub fn postcondition_holds(
    expect: &Expect,
    entity: &Value,
    inputs: &Map<String, Value>,
    policies: &Map<String, Value>,
    outputs: &Value,
) -> Result<bool, String> {
    match crate::check::eval(
        &expect.postcondition,
        entity,
        inputs,
        policies,
        Some(outputs),
    )? {
        Value::Bool(b) => Ok(b),
        other => Err(format!("postcondition is not a boolean: {other}")),
    }
}

/// Verify until the postcondition holds or `deadline` passes, polling every `every`. With
/// `wait: false` (a proposed change checked later), observe once.
pub fn verify(
    run: &mut Run,
    expect: &Expect,
    policies: &Map<String, Value>,
    obs: &mut dyn Observer,
    every: Duration,
    wait: bool,
) {
    if run.state != "verifying" {
        run.set("verifying", None, None);
    }
    let deadline = run
        .deadline
        .unwrap_or_else(|| now_secs() + parse_within(&expect.within).as_secs());
    run.deadline = Some(deadline);
    let started = Instant::now();
    loop {
        let (entity, snapshot) = match obs.observe(run, expect) {
            Ok(x) => x,
            Err(e) => {
                run.fail(format!("verification could not read facts: {e}"));
                return;
            }
        };
        use crate::decision::{Observation, observation};
        match postcondition_holds(expect, &entity, &run.inputs, policies, &run.outputs)
            .map(|holds| observation(run.held_before, holds))
        {
            Ok(result @ (Observation::Verified | Observation::HeldBefore)) => {
                run.verification =
                    Some(json!({"postcondition": expect.postcondition, "held": true,
                    "snapshot": snapshot, "after_secs": started.elapsed().as_secs(),
                    "held_before": run.held_before}));
                if result == Observation::HeldBefore {
                    run.set(
                        "unverified",
                        None,
                        Some("the postcondition already held before the run, so observing it does not show the run's effect".into()),
                    );
                } else {
                    run.set("succeeded", None, None);
                }
                return;
            }
            Ok(Observation::Waiting) => {
                run.verification =
                    Some(json!({"postcondition": expect.postcondition, "held": false,
                    "snapshot": snapshot}));
            }
            Err(e) => {
                run.fail(format!("postcondition failed to evaluate: {e}"));
                return;
            }
        }
        if !wait {
            return;
        }
        if now_secs() >= deadline {
            run.fail(format!(
                "postcondition not met within {}: {}",
                expect.within, expect.postcondition
            ));
            return;
        }
        std::thread::sleep(every);
    }
}

/// Dispatch a confirmed, approved run and carry it as far as it can go now: to a terminal state,
/// or to `proposed` / `dispatched` when the effect lands later.
pub fn execute(
    run: &mut Run,
    exec: &dyn Executor,
    ctx: &Context,
    expect: Option<&Expect>,
    policies: &Map<String, Value>,
    obs: &mut dyn Observer,
    every: Duration,
) {
    run.set("dispatched", None, None);
    run.set("running", None, None);
    let Outcome {
        status,
        outputs,
        error,
        progress,
        child,
    } = exec.run(ctx, &run.effects);
    run.outputs = outputs;
    run.progress = progress;
    // A child portal verified its own run: the parent records what the child observed.
    if let Some(c) = &child
        && status == "succeeded"
    {
        let state = c.get("state").and_then(Value::as_str).unwrap_or("");
        run.verification = Some(json!({"by": "child portal", "child_run": c.get("id"),
            "child": c.get("verification")}));
        run.child = child.clone();
        run.set("executor_succeeded", None, None);
        run.set(
            if state == "succeeded" {
                "succeeded"
            } else {
                "unverified"
            },
            None,
            None,
        );
        return;
    }
    run.child = child;
    match status.as_str() {
        "failed" => {
            run.fail(error.unwrap_or_else(|| "the executor failed".into()));
            return;
        }
        "proposed" | "dispatched" | "awaiting_approval" => {
            run.set(&status, None, error);
            let within = expect.map_or(UNOBSERVED_WITHIN, |e| e.within.as_str());
            run.deadline = Some(now_secs() + parse_within(within).as_secs());
            return;
        }
        _ => run.set("executor_succeeded", None, None),
    }
    if run.outputs["landed"] == true && !on_base(run, &ctx.cwd) {
        return;
    }
    if run.outputs["changed"] == false && !already_on_base(run, &ctx.cwd) {
        return;
    }
    done(run, expect, policies, obs, every);
}

/// A change that committed nothing is observed when its base, fetched again, is still the commit
/// the command ran on: the base already has what the run would write. Fails the run otherwise.
fn already_on_base(run: &mut Run, cwd: &std::path::Path) -> bool {
    if let Err(e) = crate::executor::unchanged(cwd, run) {
        run.fail(e);
        return false;
    }
    let base = run.outputs["base"].as_str().unwrap_or("the base");
    run.verification = Some(
        json!({"by": "base", "base": base, "commit": run.outputs["at"],
        "files": [], "checked": format!("fetched {base}: it already has what the change writes, \
            so nothing was committed")}),
    );
    true
}

/// A landed change is observed on its base: the commit is there and every file it changed has
/// the content it wrote. Fails the run otherwise.
fn on_base(run: &mut Run, cwd: &std::path::Path) -> bool {
    let base = run.outputs["base"]
        .as_str()
        .unwrap_or("the base")
        .to_owned();
    let files = match crate::executor::landed(cwd, run) {
        Err(e) => {
            run.fail(e);
            return false;
        }
        Ok(files) => files,
    };
    let differ: Vec<&str> = files
        .iter()
        .filter(|f| f["matches"] != true)
        .filter_map(|f| f["path"].as_str())
        .collect();
    if !differ.is_empty() {
        run.fail(format!(
            "the push landed, but {} on {base} differ from what it wrote",
            differ.join(", ")
        ));
        return false;
    }
    run.verification = Some(json!({"by": "base", "base": base,
        "commit": run.outputs["commit"], "files": files,
        "checked": format!("fetched {base}: the commit is on it, and every file it changed \
            has the content the preview showed")}));
    true
}

/// After the executor: check the postcondition, if the action declares one. A change observed on
/// its base needs none: its effect is the commit, and the base has it.
fn done(
    run: &mut Run,
    expect: Option<&Expect>,
    policies: &Map<String, Value>,
    obs: &mut dyn Observer,
    every: Duration,
) {
    let on_base = run.verification.take();
    match expect {
        None if on_base.is_some() => {
            run.verification = on_base;
            run.set("succeeded", None, None);
        }
        None => unobserved(run),
        Some(e) => {
            verify(run, e, policies, obs, every, true);
            if let (Some(b), Some(Value::Object(v))) = (on_base, run.verification.as_mut()) {
                v.insert("on_base".into(), b);
            }
        }
    }
}

/// No postcondition and not a change: nothing observes the effect, so the run is `unverified`.
fn unobserved(run: &mut Run) {
    run.set(
        "unverified",
        None,
        Some("the action declares no postcondition (expect)".into()),
    );
}

/// Re-check a run that is waiting on the world: a `proposed` change (merged yet?), a `dispatched`
/// workflow (finished yet?), or a federated run (asked of the child). One look, no waiting; a run
/// past its deadline fails. Returns whether the run changed.
pub fn recheck(
    run: &mut Run,
    exec: &dyn Executor,
    expect: Option<&Expect>,
    policies: &Map<String, Value>,
    obs: &mut dyn Observer,
    cwd: &std::path::Path,
) -> bool {
    if run.is_terminal() || run.state == "awaiting_approval" {
        return false;
    }
    let before = run.state.clone();
    let events = run.events.len();
    if exec.recheck(run, expect.is_some(), cwd) == Rechecked::Done {
        return run.state != before;
    }
    let Some(expect) = expect else {
        if run.state == "executor_succeeded" {
            unobserved(run);
        }
        return run.state != before;
    };
    if run.state == "dispatched" {
        return run.state != before;
    }
    verify(run, expect, policies, obs, Duration::from_secs(0), false);
    if run.state == "verifying" {
        if run.deadline.is_some_and(|dl| now_secs() >= dl) {
            let merged = if run.executor == "change" {
                " (the change is merged, but the facts this portal reads never showed its effect)"
            } else {
                ""
            };
            run.fail(format!(
                "postcondition not met within {}{merged}: {}",
                expect.within, expect.postcondition
            ));
        } else if before != "executor_succeeded" {
            // Still waiting: keep the run as it was, without a `verifying` event per look.
            run.state = before.clone();
            run.events.truncate(events);
        }
    }
    run.state != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Run {
        Run {
            id: "run_1".into(),
            action: "release".into(),
            action_version: "sha256:x".into(),
            entity: "repository:a".into(),
            inputs: Map::new(),
            requested_by: "user:bob".into(),
            via: "cli".into(),
            portal: "a".into(),
            executor: "command".into(),
            snapshot: "s".into(),
            effects: vec![],
            approval: Approval {
                required: true,
                approvers: vec![json!("group:maintainers")],
                ..Approval::default()
            },
            state: "awaiting_approval".into(),
            events: vec![],
            outputs: json!({}),
            error: None,
            verification: None,
            child: None,
            progress: vec![],
            deadline: None,
            held_before: false,
        }
    }

    #[test]
    fn a_refresh_scope_is_ids_or_an_equality_selector() {
        use seikika_model::manifest::Refresh;
        let mut r = run();
        r.inputs.insert("app".into(), json!("renovate"));
        r.outputs = json!({"installation": "inst_9"});
        let entity = json!({"id": "repository:a", "name": "a"});
        let policies = Map::new();
        let scope = |selector: Option<&str>, ids: Option<&str>| {
            refresh_scope(
                &Refresh {
                    connector: "github".into(),
                    kind: "installation".into(),
                    selector: selector.map(str::to_owned),
                    ids: ids.map(str::to_owned),
                },
                &entity,
                &r,
                &policies,
            )
        };
        assert_eq!(
            scope(Some("app == inputs.app"), None),
            Ok(Scope::Selector(
                json!({"app": "renovate"}).as_object().unwrap().clone()
            ))
        );
        assert_eq!(
            scope(
                Some("app == inputs.app && repo == 'x && y' && n == size([1, 2])"),
                None
            ),
            Ok(Scope::Selector(
                json!({"app": "renovate", "repo": "x && y", "n": 2})
                    .as_object()
                    .unwrap()
                    .clone()
            ))
        );
        assert_eq!(
            scope(None, Some("[outputs.installation, entity.name]")),
            Ok(Scope::Ids(vec!["inst_9".into(), "a".into()]))
        );
        assert!(
            scope(Some("entity.app == inputs.app"), None)
                .unwrap_err()
                .contains("bare record field")
        );
        assert!(
            scope(Some("inputs.app"), None)
                .unwrap_err()
                .contains("field == expression")
        );
        assert!(
            scope(None, Some("[1]"))
                .unwrap_err()
                .contains("not a string")
        );
        assert!(scope(None, None).is_err());
    }

    #[test]
    fn verification_distinguishes_a_new_effect_from_an_existing_condition() {
        struct Snapshot;
        impl Observer for Snapshot {
            fn observe(&mut self, _: &Run, _: &Expect) -> Result<(Value, String), String> {
                Ok((json!({"ready": true}), "after".into()))
            }
        }

        let policies = Map::new();
        for (postcondition, held_before, state, error) in [
            ("entity.ready", false, "succeeded", None),
            ("entity.ready", true, "unverified", None),
            (
                "42",
                false,
                "failed",
                Some("postcondition is not a boolean"),
            ),
            (
                "false",
                false,
                "failed",
                Some("postcondition not met within"),
            ),
        ] {
            let mut run = run();
            run.held_before = held_before;
            run.deadline = Some(0);
            let expect = Expect {
                postcondition: postcondition.into(),
                refresh: vec![],
                within: "0s".into(),
            };
            verify(
                &mut run,
                &expect,
                &policies,
                &mut Snapshot,
                Duration::ZERO,
                true,
            );

            assert_eq!(
                run.state, state,
                "{postcondition}, held_before={held_before}"
            );
            match error {
                Some(message) => assert!(run.error.as_deref().unwrap().contains(message)),
                None => {
                    assert!(run.error.is_none());
                    let observed = run.verification.unwrap();
                    assert_eq!(observed["snapshot"], "after");
                    assert_eq!(observed["held"], true);
                    assert_eq!(observed["held_before"], held_before);
                }
            }
        }
    }

    #[test]
    fn tokens_confirm_only_the_preview_they_came_from() {
        let mut inputs = Map::new();
        inputs.insert("bump".into(), "minor".into());
        let fx = vec![json!({"resource": "tag:v1.3.0"})];
        let base = Confirmed {
            version: "v1",
            inputs: &inputs,
            effects: &fx,
            basis: "b",
            actor: "user:ann",
            entity: "repository:a",
        };
        let t = confirm_token(&base, now_secs());
        assert_eq!(check_token(&t, &base), Ok(()));
        let again = confirm_token(&base, token_issued(&t).unwrap());
        assert_ne!(
            again, t,
            "two previews in one second must not share a token"
        );
        assert_eq!(check_token(&again, &base), Ok(()));
        for other in [
            Confirmed {
                effects: &[],
                ..base
            },
            Confirmed {
                basis: "other facts",
                ..base
            },
            Confirmed {
                actor: "user:bob",
                ..base
            },
            Confirmed {
                entity: "repository:b",
                ..base
            },
        ] {
            assert_eq!(check_token(&t, &other), Err(TokenError::Stale));
        }
        let old = confirm_token(&base, now_secs() - TOKEN_TTL_SECS - 1);
        assert_eq!(check_token(&old, &base), Err(TokenError::Expired));
        let future = confirm_token(&base, now_secs() + 3600);
        assert_eq!(check_token(&future, &base), Err(TokenError::Malformed));
        assert_eq!(check_token("nope", &base), Err(TokenError::Malformed));
    }

    #[test]
    fn approvals_need_someone_other_than_the_requester() {
        let mut r = run();
        assert!(r.approve("user:bob", |_| true).is_err());
        assert!(r.approve("user:eve", |_| false).is_err());
        assert_eq!(
            r.approve("user:alice", |g| g == "group:maintainers"),
            Ok(true)
        );
        assert!(r.pending_approvers().is_empty());
    }

    #[test]
    fn any_one_of_a_list_approves_but_never_the_requester() {
        let mut r = run();
        r.approval.approvers = vec![json!("user:bob|user:carol|group:sre"), json!("user:dan")];
        assert!(r.approve("user:bob", |_| true).is_err(), "the requester");
        assert!(r.approve("user:eve", |_| false).is_err(), "not listed");
        let refused: Vec<_> = r
            .events
            .iter()
            .filter(|e| e.state == "approval_refused")
            .map(|e| e.by.as_deref().unwrap_or_default())
            .collect();
        assert_eq!(
            refused,
            ["user:bob", "user:eve"],
            "each refusal is recorded"
        );
        assert_eq!(r.state, "awaiting_approval");
        assert_eq!(r.approve("user:eve", |g| g == "group:sre"), Ok(false));
        assert_eq!(r.state, "awaiting_approval");
        assert_eq!(r.pending_approvers(), vec!["user:dan".to_string()]);
        assert!(
            r.approve("user:carol", |_| false).is_err(),
            "the entry is met"
        );
        assert_eq!(r.approve("user:dan", |_| false), Ok(true));
        assert_eq!(r.state, "approved");
        let event = r.events.last().unwrap();
        assert_eq!(event.state, "approved");
        assert_eq!(event.by.as_deref(), Some("user:dan"));
        assert_eq!(event.note.as_deref(), Some("user:dan"));
        assert_eq!(r.events.iter().filter(|e| e.state == "approved").count(), 2);
        assert_eq!(r.approval.approved_by, vec!["user:eve", "user:dan"]);
        assert_eq!(
            r.approval.satisfied[0],
            Satisfied {
                approver: "user:bob|user:carol|group:sre".into(),
                by: "user:eve".into()
            }
        );
    }

    #[test]
    fn within_parses_units() {
        assert_eq!(parse_within("30s").as_secs(), 30);
        assert_eq!(parse_within("2m").as_secs(), 120);
        assert_eq!(parse_within("7d").as_secs(), 604_800);
    }

    #[test]
    fn ids_are_unique() {
        assert_ne!(new_id("run"), new_id("run"));
        assert!(new_id("run").starts_with("run_"));
    }
}
