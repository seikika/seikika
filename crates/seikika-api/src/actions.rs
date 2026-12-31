//! Self-service actions on a served portal (docs/design/action-runs.md, federated-actions.md):
//! the list with permissions (own actions and child portals'), previews with effects and a confirm
//! token, runs with approvals, and verification by observation. The preview, executors and the
//! run lifecycle are `seikika_exec`'s, the same ones `seikika run` uses in a checkout; this module
//! adds what a repo portal lacks: authorization, approvals by other people, and a run store.

use crate::control;
use crate::routes::{problem, synchronizing};
use crate::state::{AppState, Published};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use seikika_exec::federation;
use seikika_exec::prepare::{Prepared, Refused, Request, prepare};
use seikika_exec::run::{self as lifecycle, Observer, Run};
use seikika_model::manifest::Expect;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

mod line;
mod storage;
pub use line::HubLine;
pub use seikika_exec::executor::stop_commands;
pub(crate) use storage::private_directory;

fn unavailable(detail: String) -> Response {
    tracing::error!(error = %detail, "action storage unavailable");
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "run-store-unavailable",
        "action storage is unavailable; check the existing run before retrying",
    )
}

/// `run` may be stored although nobody could say so.
fn unconfirmed(detail: &str, run: &str) -> Response {
    tracing::error!(error = %detail, run, "a run may not be stored");
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "run-store-unavailable",
        format!(
            "the portal could not confirm that this run was stored, and has not started it; look \
             for {run} before you preview the action again"
        ),
    )
}

fn token_used(run: &str) -> Response {
    problem(
        StatusCode::CONFLICT,
        "token-used",
        format!("this confirm token was already used for {run}"),
    )
}

/// The connector that lists an action's effects is not registered, so they cannot be compared with
/// the ones a person confirmed or approved. Nothing was saved.
fn unreached() -> Response {
    problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "connector-unavailable",
        "the action's connector is not registered right now, so its effects cannot be checked: send the request again shortly",
    )
}

fn busy() -> Response {
    problem(
        StatusCode::CONFLICT,
        "run-busy",
        "another worker owns this run transition",
    )
}

/// Where a server without a database keeps its runs: `<state dir>/served/<portal>/runs`
/// ([`seikika_model::federation::state_dir`]).
fn runs_dir(portal: &str) -> std::path::PathBuf {
    served_dir(portal).join("runs")
}

/// `<state dir>/served/<portal>`: what a server keeps on this host for one portal.
pub fn served_dir(portal: &str) -> std::path::PathBuf {
    let base = seikika_model::federation::state_dir();
    let name: String = portal
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    base.join("served").join(name)
}

/// A run cut off by a restart while its executor was working: what it did is unknown, so it is
/// failed with that said, rather than left `running` forever or started again.
fn interrupted(r: &mut Run) -> bool {
    r.interrupted(
        &lifecycle::timestamp(),
        seikika_model::executors::detached(&r.executor),
    )
}

/// Recover abandoned dispatches under the same lease used for execution.
pub async fn restore(s: &AppState) -> Result<usize, String> {
    if s.pg.is_none() {
        let dir = runs_dir(&s.manifest.portal.name);
        tokio::task::spawn_blocking(move || storage::private_directory(&dir))
            .await
            .map_err(|e| e.to_string())??;
    }
    let runs = storage::records(s, true).await?;
    for run in &runs {
        recover_interrupted(s, run).await?;
    }
    Ok(runs.len())
}

async fn recover_interrupted(s: &AppState, run: &Run) -> Result<(), String> {
    if !matches!(
        run.state.as_str(),
        "previewed" | "confirmed" | "approved" | "running" | "dispatched"
    ) || s.control.runs.lock().unwrap().contains(&run.id)
    {
        return Ok(());
    }
    if let Some(mut lease) = storage::lease(s, &run.id).await?
        && let Some(mut current) = storage::get(s, &run.id).await?
        && interrupted(&mut current)
    {
        lease.save(&current).await?;
    }
    Ok(())
}

/// Save again each run whose notification may be missing: one that waits for approval since before
/// this server had an inbox and, without a database, one that ended just as the server stopped,
/// between the run's file and the inbox's. A run whose notification is there changes nothing.
pub(crate) async fn renotify(s: Arc<AppState>) {
    let since = seikika_connect::hub::rfc3339(lifecycle::now_secs().saturating_sub(86_400));
    let missing = |r: &Run| {
        r.state == "awaiting_approval"
            || (s.pg.is_none() && r.is_terminal() && r.events.last().is_some_and(|e| e.at >= since))
    };
    let result = async {
        for r in storage::records(&s, false)
            .await?
            .iter()
            .filter(|r| missing(r))
        {
            // Whoever holds the lease is about to save the run, with its notifications.
            if let Some(mut lease) = storage::lease(&s, &r.id).await?
                && let Some(current) = storage::get(&s, &r.id).await?
            {
                lease.save_again(&current).await?;
            }
        }
        Ok::<(), String>(())
    };
    if let Err(e) = result.await {
        tracing::error!(error = %e, "could not restore run notifications");
    }
}

/// Set on requests the MCP endpoint makes on a caller's behalf, so a run records `via: mcp`. A
/// request extension, not a header or body field, so no network caller can claim it.
#[derive(Clone, Copy, Debug)]
pub struct Via(pub &'static str);

fn program() -> std::path::PathBuf {
    seikika_model::artifacts::own_program().unwrap_or_else(|_| "seikika".into())
}

fn cwd() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_else(|_| ".".into())
}

/// The approval signing seed of `seikika run` and of a server in `dev` mode, where a caller says
/// who they are: from the environment variable `federation.signingKey` names; else, for a portal
/// that federates children, one this host generates once and keeps in
/// `<state dir>/served/<portal>/signing-key`. Other servers sign with [`served_seed`].
pub fn signing_seed(m: &seikika_model::Manifest) -> Option<String> {
    let fed = m.federation.as_ref()?;
    if let Some(var) = &fed.signing_key {
        return std::env::var(var).ok().filter(|v| !v.trim().is_empty());
    }
    fed.portals.as_ref()?;
    kept_seed(&served_dir(&m.portal.name).join("signing-key"))
        .map_err(|e| tracing::error!(error = %e, "cannot keep an approval signing key"))
        .ok()
}

/// The seed a server with authentication mode `mode` signs with. A shared server takes it from the
/// variable only, like its other secrets, and keeps it in memory.
fn served_seed(m: &seikika_model::Manifest, mode: &str) -> Option<String> {
    let named = m.federation.as_ref()?.signing_key.is_some();
    (named || mode == "dev").then(|| signing_seed(m)).flatten()
}

/// What an operator has to do before a shared server can pass approvals to child portals, if it
/// lacks `federation.signingKey`.
pub(crate) fn missing_signing_key(m: &seikika_model::Manifest, mode: &str) -> Option<String> {
    let fed = m.federation.as_ref()?;
    fed.portals.as_ref()?;
    if fed.signing_key.is_some() || mode == "dev" {
        return None;
    }
    let mut said = "this portal cannot approve its children's actions: set federation.signingKey \
                    to the name of an environment variable that holds a new key, 64 random \
                    hexadecimal characters"
        .to_owned();
    let kept = served_dir(&m.portal.name).join("signing-key");
    if kept.exists() {
        said.push_str(&format!(
            ". It no longer uses the key in {}: replace that key in each child's \
             federation.acceptApprovalsFrom, then delete the file",
            kept.display()
        ));
    }
    Some(said)
}

fn kept_seed(file: &std::path::Path) -> Result<String, String> {
    use std::io::Write;
    if let Ok(seed) = std::fs::read_to_string(file) {
        return Ok(seed.trim().to_owned());
    }
    let dir = file.parent().ok_or("no directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let seed = seikika_exec::grant::new_seed();
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    match opts.open(file) {
        Ok(mut f) => f
            .write_all(seed.as_bytes())
            .map(|()| seed)
            .map_err(|e| format!("{}: {e}", file.display())),
        // Another request wrote it first.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::fs::read_to_string(file)
            .map(|s| s.trim().to_owned())
            .map_err(|e| format!("{}: {e}", file.display())),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// `ed25519:<hex>`: the key children pin to accept this portal's approvals.
pub fn approval_key(s: &AppState) -> Option<String> {
    served_approval_key(&s.manifest, &s.config.auth_mode)
}

/// [`approval_key`] for a portal that another process serves with authentication mode `mode`
/// (`seikika serve --detach`).
pub fn served_approval_key(m: &seikika_model::Manifest, mode: &str) -> Option<String> {
    seikika_exec::grant::public_key(&served_seed(m, mode)?).ok()
}

/// The key children pin to accept what `seikika run` approves without a server.
pub fn approval_key_for(m: &seikika_model::Manifest) -> Option<String> {
    seikika_exec::grant::public_key(&signing_seed(m)?).ok()
}

/// A portal with git children (`federation.children`) re-reads their branches before it says
/// what they offer or prepares a run on one, so a definition pushed a moment ago counts.
async fn fresh_children(s: &Arc<AppState>, user: &str) {
    let connector = seikika_model::federation::CONNECTOR;
    let has_children = s
        .manifest
        .federation
        .as_ref()
        .is_some_and(|f| !f.children.is_empty());
    if !has_children {
        return;
    }
    if s.hub.first_sync(connector, "portal").is_none() {
        if !crate::connectors::reads_children(s) {
            return;
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        while s.hub.first_sync(connector, "portal").is_none()
            && tokio::time::Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if let Some(v) = s.hub.first_sync(connector, "portal") {
            let _ = s.wait_for(v, Duration::from_secs(10)).await;
        }
        return;
    }
    if !s.hub.can_refresh(connector, "portal", "external_ids") {
        return;
    }
    let Some(p) = s.snapshot() else {
        return;
    };
    let ids: Vec<String> = p
        .derived
        .entities
        .values()
        .flat_map(|e| &e.records)
        .filter(|(c, k, _)| c == connector && k == "portal")
        .map(|(_, _, x)| x.clone())
        .collect();
    if ids.is_empty() {
        return;
    }
    let request = seikika_connect::Request {
        kind: Some("portal".into()),
        external_ids: ids,
        reason: "read the children's branches".into(),
        requested_by: user.to_owned(),
        ..seikika_connect::Request::new(connector, "refresh", "interactive", 30_000)
    };
    match control::enqueue(s, request).await {
        Ok(id) => {
            let _ = s.hub.wait(&id, Duration::from_secs(30)).await;
        }
        Err(e) => tracing::warn!(error = %e, "could not read the children's branches"),
    }
    let version = s.store.input_version().await.unwrap_or(0);
    s.changed.notify_one();
    let _ = s.wait_for(version, Duration::from_secs(10)).await;
}

/// Query of `GET /v1/actions`.
#[derive(Deserialize)]
pub struct ListQuery {
    entity: Option<String>,
}

/// The action and run routes: list, preview and start actions; read, approve, cancel and verify
/// runs.
pub fn routes() -> axum::Router<Arc<AppState>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/v1/actions", get(list))
        .route("/v1/actions/{name}/previews", post(preview))
        .route("/v1/actions/{name}/runs", post(create_run))
        .route("/v1/runs", get(list_runs))
        .route("/v1/runs/{id}", get(get_run))
        .route("/v1/runs/{id}/approvals", post(approve))
        .route("/v1/runs/{id}/cancel", post(cancel))
        .route("/v1/runs/{id}/verify", post(verify))
}

/// `GET /v1/actions?entity=` — the actions offered (on the entity), with whether the caller may
/// run them. A child portal's actions are offered on its portal entity.
pub async fn list(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> Response {
    let (caller, p, _guard) = match guarded(&s, &headers, ActionRequest::Read).await {
        Ok(context) => context,
        Err(r) => return r,
    };
    let read = crate::graphql::Read::guarded(s, caller, p);
    crate::graphql::published(
        read,
        crate::graphql::documents::ACTIONS,
        json!({"entity":q.entity}),
    )
    .await
}

pub(crate) async fn list_data(
    read: &crate::graphql::Read,
    entity: Option<String>,
) -> Result<Value, Response> {
    let crate::graphql::Read {
        state: s,
        snapshot: p,
        caller,
        ..
    } = read;
    let q = ListQuery { entity };
    let all = federation::offered(&s.manifest, &p.derived);
    let on = federation::on_entity(&all, &p.derived, q.entity.as_deref());
    // The entities the answer may name: the one asked about, or every target of every action, and
    // the child portals that could not be read.
    let unreadable = federation::unreadable(&s.manifest, &p.derived);
    let mut named: BTreeSet<String> = match &q.entity {
        Some(id) => [id.clone()].into(),
        None => targets(p, &on),
    };
    named.extend(
        unreadable
            .iter()
            .filter_map(|u| u["entity"].as_str().map(str::to_owned)),
    );
    let seen = seen(s, p, caller, &named).await?;
    if let Some(id) = &q.entity
        && !seen.contains(id)
    {
        return Err(crate::routes::missing_entity(id));
    }
    let mut out = Vec::new();
    for o in on {
        // A child portal the caller may not see offers them nothing.
        if o.entity.as_ref().is_some_and(|e| !seen.contains(e)) {
            continue;
        }
        let a = &o.action;
        let target = q.entity.clone().or_else(|| o.entity.clone());
        let allowed = match &target {
            Some(id) => Some(s.allowed(caller, &a.permission, id).await?),
            None => None,
        };
        let mut v = federation::describe(o, &p.derived);
        if let Some(entities) = v["entities"].as_array_mut() {
            entities.retain(|e| e.as_str().is_some_and(|e| seen.contains(e)));
        }
        v["scope"] = json!(a.scope);
        v["permission"] = json!(a.permission);
        v["allowed"] = json!(allowed);
        v["annotations"] = json!(a.annotations);
        out.push(v);
    }
    Ok(
        json!({"snapshot": p.snapshot_id, "actions": out, "approval_key": approval_key(s),
        "unreadable": unreadable
            .into_iter()
            .filter(|u| u["entity"].as_str().is_some_and(|e| seen.contains(e)))
            .collect::<Vec<_>>()}),
    )
}

/// Every entity the offers apply to.
fn targets(p: &Published, offers: &[&federation::Offered]) -> BTreeSet<String> {
    let mut ids: BTreeSet<String> = offers.iter().filter_map(|o| o.entity.clone()).collect();
    let kinds: BTreeSet<&str> = offers
        .iter()
        .filter(|o| o.entity.is_none())
        .map(|o| o.action.kind.as_str())
        .collect();
    let of_kind = p.derived.entities.iter();
    ids.extend(
        of_kind
            .filter(|(_, e)| kinds.contains(e.kind.as_str()))
            .map(|(id, _)| id.clone()),
    );
    ids
}

/// Those of `ids` that exist and the caller may see.
async fn seen(
    s: &AppState,
    p: &Published,
    caller: &crate::access::Caller,
    ids: &BTreeSet<String>,
) -> Result<BTreeSet<String>, Response> {
    // Those that do not exist are asked about too: an answer that came sooner would tell.
    let visibility = crate::reads::visibilities(s, caller, ids).await?;
    Ok(visibility
        .into_iter()
        .filter(|(id, v)| v.view && p.derived.entities.contains_key(id))
        .map(|(id, _)| id)
        .collect())
}

/// The offer a request names, among the entities the caller may see: a hidden one is answered as
/// one that does not exist.
async fn resolve<'a>(
    s: &AppState,
    p: &Published,
    caller: &crate::access::Caller,
    all: &'a [federation::Offered],
    name: &str,
    entity: Option<&str>,
) -> Result<(&'a federation::Offered, String), Response> {
    // The usual request names an entity the action applies to: one check, not one per target.
    let known = match entity {
        Some(id) => {
            let seen = seen(s, p, caller, &[id.to_owned()].into()).await?;
            seen.contains(id)
        }
        None => false,
    };
    if known && let Ok(found) = federation::resolve(all, &p.derived, name, entity, &|_| true) {
        return Ok(found);
    }
    let named: Vec<&federation::Offered> = all.iter().filter(|o| o.action.name == name).collect();
    let mut ids = targets(p, &named);
    ids.extend(all.iter().filter_map(|o| o.entity.clone()));
    let broken = federation::unreadable(&s.manifest, &p.derived);
    ids.extend(
        broken
            .iter()
            .filter_map(|u| u["entity"].as_str().map(str::to_owned)),
    );
    let seen = seen(s, p, caller, &ids).await?;
    // An action only a hidden child portal offers is one that does not exist.
    let named = named
        .iter()
        .any(|o| o.entity.as_ref().is_none_or(|e| seen.contains(e)));
    federation::resolve(all, &p.derived, name, entity, &|id| seen.contains(id)).map_err(|e| {
        let code = if !named {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        let mut r = problem(code, "not-offered", e);
        if let Some(id) = entity.filter(|_| !known) {
            let missing = crate::audit::Missing::Entity(id.to_owned());
            r.extensions_mut().insert(missing);
        }
        r
    })
}

/// Body of a preview or a run.
#[derive(Deserialize)]
pub struct RunBody {
    entity: Option<String>,
    #[serde(default)]
    inputs: Map<String, Value>,
    confirm_token: Option<String>,
}

#[derive(Clone, Copy)]
enum ActionRequest {
    Read,
    Run,
    Approval,
    Cancel,
    Verify,
}

/// Why a request was not answered from the snapshot it started on.
enum Unanswered {
    /// The catalog or its permissions were published again meanwhile. Nothing was saved or
    /// started, so the request can be prepared again on the new snapshot.
    Moved,
    /// The answer, whatever the snapshot.
    Refused(Response),
}

impl From<Response> for Unanswered {
    fn from(r: Response) -> Self {
        Self::Refused(r)
    }
}

/// How often one request is prepared on a newer snapshot before the caller has to send it again.
const MOVES: u32 = 8;
/// How long a request waits for the snapshot that replaced its own.
const MOVE_WAIT: Duration = Duration::from_secs(2);

/// Counts the snapshots one request was prepared on.
#[derive(Default)]
pub(crate) struct Moves(u32);

impl Moves {
    /// Whether to prepare the request again, once a snapshot other than `old` is published. The
    /// wait is bounded because the refusal may also come from another instance publishing, which
    /// can leave this one's snapshot as it was.
    pub(crate) async fn again(&mut self, s: &AppState, old: &Arc<Published>) -> bool {
        self.0 += 1;
        if self.0 >= MOVES {
            return false;
        }
        s.changed.notify_one();
        let deadline = tokio::time::Instant::now() + MOVE_WAIT;
        while tokio::time::Instant::now() < deadline
            && s.snapshot().is_none_or(|p| Arc::ptr_eq(&p, old))
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        true
    }
}

/// The caller and the snapshot, held so that neither changes while the answer is written.
async fn guarded(
    s: &Arc<AppState>,
    headers: &HeaderMap,
    request: ActionRequest,
) -> Result<
    (
        crate::access::Caller,
        Arc<Published>,
        crate::state::PermissionGuard,
    ),
    Response,
> {
    let mut moves = Moves::default();
    loop {
        let (caller, p) = action_context(s, headers, request, &moves).await?;
        if let Ok(guard) = s.guard_permissions(&p).await {
            return Ok((caller, p, guard));
        }
        if !moves.again(s, &p).await {
            return Err(synchronizing());
        }
    }
}

/// Resolve the caller against the same publication used by subsequent action decisions.
async fn action_context(
    s: &Arc<AppState>,
    headers: &HeaderMap,
    request: ActionRequest,
    moves: &Moves,
) -> Result<(crate::access::Caller, Arc<Published>), Response> {
    let authenticate = async || {
        let caller = s.caller(headers).await?;
        if matches!(
            request,
            ActionRequest::Run | ActionRequest::Approval | ActionRequest::Cancel
        ) && let Some(refusal) = claim_only(s, &caller)
        {
            return Err(refusal);
        }
        if matches!(request, ActionRequest::Approval) && !interactive(s, &caller) {
            return Err(problem(
                StatusCode::FORBIDDEN,
                "approval-needs-a-person",
                format!(
                    "approvals need an interactive sign-in (proxy or OIDC), not a {} credential: approve in the portal's UI",
                    caller.method
                ),
            ));
        }
        Ok(caller)
    };
    if matches!(request, ActionRequest::Run | ActionRequest::Approval) && s.control.draining() {
        // The confirm token stays unspent, so the same request works on another instance.
        return Err(problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "stopping",
            "this instance is shutting down: send the request again",
        ));
    }
    // Authenticate even during startup so invalid credentials receive their usual refusal.
    let mut snapshot = s.snapshot();
    let mut caller = authenticate().await?;
    // An instance that another one overtook while publishing has no snapshot for a moment.
    if snapshot.is_none() {
        snapshot = s.wait_for(0, MOVE_WAIT).await;
        caller = authenticate().await?;
    }
    // Reading the children publishes too, so a request prepared again keeps what it read first.
    if moves.0 == 0
        && matches!(
            request,
            ActionRequest::Read | ActionRequest::Run | ActionRequest::Approval
        )
        && s.manifest
            .federation
            .as_ref()
            .is_some_and(|f| !f.children.is_empty())
    {
        fresh_children(s, &caller.user).await;
        snapshot = s.snapshot();
        caller = authenticate().await?;
    }
    Ok((caller, snapshot.ok_or_else(synchronizing)?))
}

/// Authorize and prepare: the shared step of a preview and a run.
async fn prepared(
    s: &Arc<AppState>,
    p: &Arc<Published>,
    user: &str,
    caller: &crate::access::Caller,
    name: &str,
    body: &RunBody,
) -> Result<Prepared, Unanswered> {
    let all = federation::offered(&s.manifest, &p.derived);
    let (off, entity) = resolve(s, p, caller, &all, name, body.entity.as_deref()).await?;
    crate::audit::note(|n| n.target = Some(entity.clone()));
    // A server previews and runs child code only where the child said it may and this portal's
    // runners admit it: a preview runs the child's own commands.
    if let Some(c) = &off.child
        && let Err((code, e)) = c.served()
    {
        return Err(problem(StatusCode::CONFLICT, code, e).into());
    }
    authorize(s, caller, user, &off.action.permission, &entity).await?;
    let manifest = s.manifest.clone();
    let derived = p.derived.clone();
    let (name, entity, inputs, user) = (
        name.to_owned(),
        entity.clone(),
        body.inputs.clone(),
        user.to_owned(),
    );
    // A preview may invoke a child executor. Admit that invocation under the
    // same identity and permission revision, then release the fence while it runs.
    let guard = s
        .guard_permissions(p)
        .await
        .map_err(|_| Unanswered::Moved)?;
    let st = s.clone();
    let task = tokio::task::spawn_blocking(move || {
        let program = program();
        HubLine::scoped(&st, || {
            prepare(
                &manifest,
                &derived,
                Request {
                    action: &name,
                    entity: Some(&entity),
                    inputs,
                    actor: &user,
                    cwd: cwd(),
                    program: &program,
                },
            )
        })
    });
    drop(guard);
    let result = task
        .await
        .map_err(|e| problem(StatusCode::INTERNAL_SERVER_ERROR, "internal", e.to_string()))?;
    let mut x = result.map_err(refusal)?;
    if let Some(b) = refuses_approvals(s, &x) {
        x.blockers.push(b);
    }
    Ok(x)
}

async fn authorize(
    s: &AppState,
    caller: &crate::access::Caller,
    user: &str,
    permission: &str,
    entity: &str,
) -> Result<(), Response> {
    crate::audit::note(|n| n.detail("permission", permission));
    if s.allowed(caller, permission, entity).await? {
        return Ok(());
    }
    let mut r = problem(
        StatusCode::FORBIDDEN,
        "forbidden",
        format!("{user} lacks `{permission}` on {entity}"),
    );
    if let Ok(h) = permission.parse() {
        r.headers_mut().insert("x-seikika-missing-relation", h);
    }
    Err(r)
}

fn refusal(e: Refused) -> Response {
    match e {
        Refused::Invalid(e) => problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid-inputs",
            e.join("; "),
        ),
        Refused::Unknown(e) => problem(StatusCode::NOT_FOUND, "not-found", e),
        Refused::Executor(e) => problem(StatusCode::BAD_GATEWAY, "executor", e),
    }
}

/// A child whose approval rule this portal must satisfy, but that would not accept this portal's
/// signed approvals: approving here could never start the run, so the preview says so first.
fn refuses_approvals(s: &AppState, p: &Prepared) -> Option<String> {
    let child = p.preview.child.as_ref()?;
    let c = p.offered.child.as_ref()?;
    let needs = child["approval"]["required"] == true && child["approval"]["by_review"] != true;
    if !needs {
        return None;
    }
    let ours = approval_key(s);
    let name = &s.manifest.portal.name;
    let pinned = child["accepts_approvals_from"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["portal"] == name.as_str() && ours.as_deref().is_some_and(|k| t["key"] == k));
    (!pinned).then(|| match ours {
        None => format!(
            "child-refuses-approvals: portal {} requires approval, and this portal has no signing key to pass approvals with: its operator sets federation.signingKey to the name of a variable that holds one",
            c.portal
        ),
        Some(k) => format!(
            "child-refuses-approvals: portal {} requires approval and does not pin this portal's key; add {{portal: {name}, key: {k}}} to its federation.acceptApprovalsFrom",
            c.portal
        ),
    })
}

/// Name in the audit log which action a request asks for, and on what if it says so.
fn asked(name: &str, body: &RunBody) {
    crate::audit::note(|n| {
        n.detail("action", name);
        if body.entity.is_some() {
            n.target.clone_from(&body.entity);
        }
    });
}

/// `POST /v1/actions/{name}/previews` — validation, blockers, approvals, the executor's effects
/// and a confirm token. Changes nothing.
pub async fn preview(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(body): Json<RunBody>,
) -> Response {
    asked(&name, &body);
    let mut moves = Moves::default();
    loop {
        let context = action_context(&s, &headers, ActionRequest::Read, &moves).await;
        let (caller, snapshot) = match context {
            Ok(c) => c,
            Err(r) => return r,
        };
        match preview_on(&s, &snapshot, &caller, &name, &body).await {
            Ok(r) | Err(Unanswered::Refused(r)) => return r,
            Err(Unanswered::Moved) if moves.again(&s, &snapshot).await => {}
            Err(Unanswered::Moved) => return synchronizing(),
        }
    }
}

async fn preview_on(
    s: &Arc<AppState>,
    snapshot: &Arc<Published>,
    caller: &crate::access::Caller,
    name: &str,
    body: &RunBody,
) -> Result<Response, Unanswered> {
    let result = prepared(s, snapshot, &caller.user, caller, name, body).await;
    let Ok(_guard) = s.guard_permissions(snapshot).await else {
        return Err(Unanswered::Moved);
    };
    let p = result?;
    let mut doc = p.doc(&s.manifest.portal.name);
    doc["snapshot"] = json!(snapshot.snapshot_id);
    doc["requested_by"] = json!(caller.user);
    shape_related(s, snapshot, caller, &mut doc["related"]).await?;
    // A child's lookups are its own: this portal cannot tell who may see them.
    if let Some(child) = doc["child"].as_object_mut() {
        child.remove("related");
    }
    Ok(Json(doc).into_response())
}

/// Keep of a preview's lookups what the caller may read. The executor gets them whole; the person
/// asking gets the entities they may see, with hidden facets replaced by markers.
async fn shape_related(
    s: &AppState,
    p: &Published,
    caller: &crate::access::Caller,
    related: &mut Value,
) -> Result<(), Response> {
    let lookups = || related.as_object().into_iter().flat_map(Map::values);
    let ids: BTreeSet<String> = lookups()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|e| e["id"].as_str().map(str::to_owned))
        .collect();
    let visibility = crate::reads::visibilities(s, caller, &ids).await?;
    for lookup in related
        .as_object_mut()
        .into_iter()
        .flat_map(Map::values_mut)
    {
        let Some(found) = lookup.as_array_mut() else {
            continue;
        };
        *found = found
            .iter()
            .filter_map(|e| {
                let id = e["id"].as_str()?;
                let vis = visibility.get(id).copied().filter(|v| v.view)?;
                let mut fields = s.visible_fields(p, caller, id, vis, None)?;
                fields.insert("id".into(), id.into());
                Some(Value::Object(fields))
            })
            .collect();
    }
    Ok(())
}

/// Reads facts for verification from the published snapshots, asking connectors to re-read them
/// first, at verification priority: the scopes `expect.refresh` names or, without them, the
/// records behind the entity. It asks again at most every [`REREAD_EVERY`] while it polls.
struct Served {
    s: Arc<AppState>,
    asked: Option<std::time::Instant>,
    /// The lease of a run that this observer's host is executing.
    lease: Option<storage::RunLease>,
}

/// How often verification asks the connectors to re-read the same facts.
const REREAD_EVERY: Duration = Duration::from_secs(15);

impl Served {
    fn new(s: &Arc<AppState>) -> Self {
        Self {
            s: s.clone(),
            asked: None,
            lease: None,
        }
    }

    /// Queue one verification refresh, if `connector` registered that scope for `kind`.
    fn reread(&self, run: &Run, connector: &str, kind: &str, scope: lifecycle::Scope) {
        let by = match scope {
            lifecycle::Scope::Ids(_) => "external_ids",
            lifecycle::Scope::Selector(_) => "selector",
        };
        if !self.s.hub.can_refresh(connector, kind, by) {
            tracing::warn!(
                run = run.id,
                connector,
                kind,
                "verification cannot refresh {kind} by {by}: the connector does not register it"
            );
            return;
        }
        let mut r = seikika_connect::Request {
            kind: Some(kind.to_owned()),
            reason: format!("verify run {}", run.id),
            requested_by: run.requested_by.clone(),
            ..seikika_connect::Request::new(connector, "refresh", "verification", 60_000)
        };
        match scope {
            lifecycle::Scope::Ids(ids) => r.external_ids = ids,
            lifecycle::Scope::Selector(m) => r.selector = Some(Value::Object(m)),
        }
        // Runs off the async workers, inside the runtime that drives them.
        let queued = tokio::runtime::Handle::current().block_on(control::enqueue(&self.s, r));
        if let Err(e) = queued {
            tracing::warn!(run = run.id, connector, error = %e, "verification could not ask for a refresh");
        }
    }
}

impl Observer for Served {
    fn executed(&mut self, run: &Run) {
        if let Some(lease) = &mut self.lease {
            let saved = tokio::runtime::Handle::current().block_on(lease.save_outcome(run));
            if let Err(e) = saved {
                tracing::error!(error=%e, run=run.id, "could not persist executor outcome");
            }
        }
    }

    /// A server that stops leaves the check to the one that starts next.
    fn stopping(&self) -> bool {
        self.lease.is_some() && self.s.control.draining()
    }

    fn observe(&mut self, run: &Run, expect: &Expect) -> Result<(Value, String), String> {
        let p = self.s.snapshot().ok_or("no snapshot")?;
        let entity = p
            .derived
            .entity_json(&run.entity)
            .ok_or_else(|| format!("{} is gone", run.entity))?;
        if self.asked.is_none_or(|t| t.elapsed() >= REREAD_EVERY) {
            self.asked = Some(std::time::Instant::now());
            if expect.refresh.is_empty() {
                for (connector, kind, ext) in p
                    .derived
                    .entities
                    .get(&run.entity)
                    .map(|e| e.records.clone())
                    .unwrap_or_default()
                {
                    self.reread(run, &connector, &kind, lifecycle::Scope::Ids(vec![ext]));
                }
            }
            for r in &expect.refresh {
                let scope = lifecycle::refresh_scope(r, &entity, run, &self.s.manifest.policies)?;
                self.reread(run, &r.connector, &r.kind, scope);
            }
        }
        Ok((entity, p.snapshot_id.clone()))
    }
}

/// A run that this process is executing, until it is dropped.
struct OwnRun(Arc<AppState>, String);

impl OwnRun {
    fn start(s: &Arc<AppState>, id: &str) -> Self {
        s.control.runs.lock().unwrap().insert(id.to_owned());
        Self(s.clone(), id.to_owned())
    }
}

impl Drop for OwnRun {
    fn drop(&mut self) {
        self.0.control.runs.lock().unwrap().remove(&self.1);
    }
}

/// Execute a confirmed (and approved) run in the background, storing each outcome. `grant`
/// carries the run's approvals to a child portal.
fn start(
    s: &Arc<AppState>,
    p: Prepared,
    run: Run,
    grant: Option<String>,
    lease: storage::RunLease,
) {
    let s = s.clone();
    let executing = control::Executing::start(&s);
    let own = OwnRun::start(&s, &run.id);
    tokio::spawn(async move {
        let (_executing, own) = (executing, own);
        let mut run = run;
        let result = tokio::task::spawn_blocking(move || {
            let line_state = s.clone();
            HubLine::scoped(&line_state, move || {
                let mut ctx = p.context(&run);
                ctx.grant = grant;
                let mut obs = Served::new(&s);
                obs.lease = Some(lease);
                lifecycle::execute(
                    &mut run,
                    p.exec.as_ref(),
                    &ctx,
                    p.offered.action.expect.as_ref(),
                    &s.manifest.policies,
                    &mut obs,
                    Duration::from_secs(2),
                );
                (run, obs.lease)
            })
        })
        .await;
        if let Ok((run, Some(lease))) = result
            && let Err(e) = storage::keep_outcome(&own.0, lease, &run).await
        {
            tracing::error!(error=%e, run=run.id, "could not persist executor outcome");
        }
    });
}

/// `POST /v1/actions/{name}/runs` — run a previewed action. The confirm token must come from a
/// preview of the same inputs, effects and facts, less than ten minutes old.
pub async fn create_run(
    State(s): State<Arc<AppState>>,
    via: Option<axum::Extension<Via>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(body): Json<RunBody>,
) -> Response {
    let via = via.map_or("api", |v| v.0.0);
    asked(&name, &body);
    let mut moves = Moves::default();
    loop {
        let context = action_context(&s, &headers, ActionRequest::Run, &moves).await;
        let (caller, snapshot) = match context {
            Ok(c) => c,
            Err(r) => return r,
        };
        match run_on(&s, &snapshot, &caller, via, &name, &body).await {
            Ok(r) | Err(Unanswered::Refused(r)) => return r,
            Err(Unanswered::Moved) if moves.again(&s, &snapshot).await => {}
            Err(Unanswered::Moved) => return synchronizing(),
        }
    }
}

/// Admit and start a run prepared on `snapshot`. The confirm token is checked against the facts of
/// that snapshot, and [`Unanswered::Moved`] is only returned before the token is spent.
async fn run_on(
    s: &Arc<AppState>,
    snapshot: &Arc<Published>,
    caller: &crate::access::Caller,
    via: &str,
    name: &str,
    body: &RunBody,
) -> Result<Response, Unanswered> {
    let Some(token) = body.confirm_token.clone() else {
        return Ok(problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "confirm-token-required",
            "preview the action first and pass its confirm_token",
        ));
    };
    let result = prepared(s, snapshot, &caller.user, caller, name, body).await;
    let Ok(guard) = s.guard_permissions(snapshot).await else {
        return Err(Unanswered::Moved);
    };
    let p = result?;
    if let Err(e) = p.confirm(&token) {
        if e == lifecycle::TokenError::Stale && p.preview.unreached {
            return Ok(unreached());
        }
        let code = match e {
            lifecycle::TokenError::Stale => "preview-stale",
            lifecycle::TokenError::Expired => "token-expired",
            lifecycle::TokenError::Malformed => "token-malformed",
        };
        return Ok(problem(StatusCode::CONFLICT, code, e.to_string()));
    }
    if !p.blockers.is_empty() {
        return Ok(problem(
            StatusCode::CONFLICT,
            "blocked",
            p.blockers.join("; "),
        ));
    }
    let run_id = seikika_exec::run::confirmation_run_id(&token);
    let mut lease = match storage::lease(s, &run_id).await {
        Ok(Some(lease)) => lease,
        Ok(None) => return Ok(token_used(&run_id)),
        Err(e) => return Ok(unavailable(e)),
    };
    let mut run = p.new_run(
        run_id,
        &caller.user,
        via.to_owned(),
        &s.manifest.portal.name,
        &snapshot.snapshot_id,
    );
    let work = run.admit(&lifecycle::timestamp(), p.reviewed);
    crate::audit::note(|n| {
        n.detail("run", run.id.as_str());
        n.detail("state", run.state.as_str());
    });
    // Started now, it could only fail. A run that waits for approval is checked when it is approved.
    if work == lifecycle::Work::Dispatch && p.preview.unreached {
        return Ok(unreached());
    }
    match lease
        .admit(&token, &run, snapshot.permission_generation, &guard)
        .await
    {
        Ok(true) => lease.record_run(&run),
        Ok(false) => return Ok(token_used(&run.id)),
        Err(e) => return Ok(unconfirmed(&e, &run.id)),
    }
    if work == lifecycle::Work::Dispatch {
        start(s, p, run.clone(), None, lease);
    }
    Ok((StatusCode::ACCEPTED, Json(run_doc(&run))).into_response())
}

/// Query of `GET /v1/runs`.
#[derive(Deserialize)]
pub struct RunsQuery {
    entity: Option<String>,
    state: Option<String>,
}

/// A run as the API returns it: the record plus who it still waits for.
fn run_doc(r: &Run) -> Value {
    let mut v = json!(r);
    v["pending_approvers"] = json!(r.pending_approvers());
    v
}

fn run_summary(r: &Run) -> Value {
    json!({"id": r.id, "action": r.action, "entity": r.entity, "state": r.state,
        "started": r.events.first().map(|e| e.at.clone())})
}

/// Use the same field boundary for reads, verification and approvals.
async fn run_response(s: &Arc<AppState>, caller: &crate::access::Caller, run: &Run) -> Response {
    match run_for_viewer(s, caller, run).await {
        Ok(doc) => private_run_json(doc),
        Err(response) => response,
    }
}

async fn run_for_viewer(
    s: &Arc<AppState>,
    caller: &crate::access::Caller,
    run: &Run,
) -> Result<Value, Response> {
    if caller.reader.admin || caller.user == run.requested_by {
        return Ok(run_doc(run));
    }
    let visibility = s.visibility(caller, &[&run.entity]).await?;
    Ok(if visibility.first().is_some_and(|v| v.view && v.details) {
        run_doc(run)
    } else {
        run_summary(run)
    })
}

fn private_run_json(body: Value) -> Response {
    (
        [(axum::http::header::CACHE_CONTROL, "private, no-store")],
        Json(body),
    )
        .into_response()
}

/// `GET /v1/runs?entity=&state=` — runs on entities the caller can see.
pub async fn list_runs(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<RunsQuery>,
) -> Response {
    crate::graphql::account(
        s,
        headers,
        crate::graphql::documents::RUNS,
        json!({"entity":q.entity,"state":q.state}),
    )
    .await
}

pub(crate) async fn runs_data(
    s: &Arc<AppState>,
    caller: &crate::access::Caller,
    entity: Option<String>,
    state: Option<String>,
) -> Result<Value, Response> {
    let q = RunsQuery { entity, state };
    let mut runs: Vec<Run> = storage::records(s, false)
        .await
        .map_err(unavailable)?
        .into_iter()
        .filter(|r| q.entity.as_ref().is_none_or(|e| &r.entity == e))
        .filter(|r| q.state.as_ref().is_none_or(|st| &r.state == st))
        .collect();
    // Newest last. The records come in order of their ids, which say nothing about time.
    runs.sort_by(|a, b| {
        let started = |r: &Run| r.events.first().map(|e| e.at.clone());
        (started(a), &a.id).cmp(&(started(b), &b.id))
    });
    let ids: Vec<&str> = runs.iter().map(|r| r.entity.as_str()).collect();
    let vis = s.visibility(caller, &ids).await?;
    let shown: Vec<Value> = runs
        .iter()
        .zip(vis)
        .filter(|(r, v)| v.view || r.requested_by == caller.user)
        .map(|(r, v)| {
            let mut doc = run_summary(r);
            if caller.reader.admin || r.requested_by == caller.user || v.details {
                doc["requested_by"] = json!(r.requested_by);
                doc["pending_approvers"] = json!(r.pending_approvers());
            }
            doc
        })
        .collect();
    Ok(json!({"runs": shown}))
}

/// Name in the audit log what a request about a run is about.
fn about(run: &Run) {
    crate::audit::note(|n| {
        n.detail("action", run.action.as_str());
        n.detail("entity", run.entity.as_str());
    });
}

async fn visible_run(
    s: &Arc<AppState>,
    caller: &crate::access::Caller,
    id: &str,
) -> Result<Run, Response> {
    let not_found = |there: bool| {
        let detail = format!("no run {id}");
        let mut r = problem(StatusCode::NOT_FOUND, "not-found", detail);
        r.extensions_mut()
            .insert(crate::audit::Missing::Other(there));
        r
    };
    let Some(run) = storage::get(s, id).await.map_err(unavailable)? else {
        // Ask as if it were there: an answer that came sooner would tell that it is not.
        let snapshot = s.snapshot();
        let any = snapshot
            .as_ref()
            .and_then(|p| p.derived.entities.keys().next());
        let kind = any.and_then(|id| id.split(':').next()).unwrap_or_default();
        s.visibility(caller, &[&format!("{kind}:{id}")]).await?;
        return Err(not_found(false));
    };
    if run.requested_by == caller.user {
        about(&run);
        return Ok(run);
    }
    let v = s.visibility(caller, &[run.entity.as_str()]).await?;
    if v.first().is_some_and(|v| v.view) {
        about(&run);
        Ok(run)
    } else {
        Err(not_found(true))
    }
}

/// `GET /v1/runs/{id}` — the run record: every state, the effects, approvals and verification.
pub async fn get_run(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    crate::graphql::account(s, headers, crate::graphql::documents::RUN, json!({"id":id})).await
}

pub(crate) async fn run_data(
    s: &Arc<AppState>,
    caller: &crate::access::Caller,
    id: &str,
) -> Result<Value, Response> {
    let run = visible_run(s, caller, id).await?;
    let mut doc = run_for_viewer(s, caller, &run).await?;
    if doc.get("effects").is_some() {
        if run.state == "awaiting_approval" {
            doc["can_review"] = json!(can_review(s, caller, &run).await);
        }
        if run.cancellable() && can_cancel(caller, &run) && claim_only(s, caller).is_none() {
            doc["can_cancel"] = json!(true);
        }
    }
    Ok(doc)
}

fn can_cancel(caller: &crate::access::Caller, run: &Run) -> bool {
    run.requested_by == caller.user || caller.reader.admin
}

async fn can_review(s: &AppState, caller: &crate::access::Caller, run: &Run) -> bool {
    interactive(s, caller)
        && claim_only(s, caller).is_none()
        && caller.user.starts_with("user:")
        && !caller.user.eq_ignore_ascii_case(&run.requested_by)
        && !run
            .approval
            .approved_by
            .iter()
            .any(|user| user.eq_ignore_ascii_case(&caller.user))
        && memberships(s, caller, run)
            .await
            .is_ok_and(|member| !member.is_empty())
}

/// Body of `POST /v1/runs/{id}/approvals`.
#[derive(Deserialize)]
pub struct ApprovalBody {
    /// `approve` (default) or `reject`.
    #[serde(default)]
    decision: ApprovalDecision,
    note: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ApprovalDecision {
    #[default]
    Approve,
    Reject,
}

/// `POST /v1/runs/{id}/approvals` — approve or reject a run awaiting approval. The approver must
/// be one of the pending approvers (a user, or a member of a group), not the requester, and signed
/// in interactively (D57): a personal access token or an MCP session can't approve. The last
/// approval starts the run.
pub async fn approve(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ApprovalBody>,
) -> Response {
    let mut moves = Moves::default();
    let mut held = None;
    loop {
        let context = action_context(&s, &headers, ActionRequest::Approval, &moves).await;
        let (caller, snapshot) = match context {
            Ok(c) => c,
            Err(r) => return r,
        };
        // The lease stays held between tries: nobody else decides on the run meanwhile.
        let (run, lease) = match held.take() {
            // What the caller may see can have changed with the snapshot.
            Some(lease) => match visible_run(&s, &caller, &id).await {
                Ok(run) => (run, lease),
                Err(r) => return r,
            },
            None => match locked_visible_run(&s, &caller, &id).await {
                Ok(pair) => pair,
                Err(r) => return r,
            },
        };
        match decide_on(&s, &snapshot, &caller, run, lease, &body).await {
            Ok(r) | Err((Unanswered::Refused(r), _)) => return r,
            Err((Unanswered::Moved, lease)) => held = Some(lease),
        }
        if !moves.again(&s, &snapshot).await {
            return synchronizing();
        }
    }
}

/// Record a decision taken on `snapshot`, and start the run if it was the last one needed. Hands
/// the lease back when nothing was saved because the snapshot moved.
async fn decide_on(
    s: &Arc<AppState>,
    snapshot: &Arc<Published>,
    caller: &crate::access::Caller,
    mut run: Run,
    mut lease: storage::RunLease,
    body: &ApprovalBody,
) -> Result<Response, (Unanswered, storage::RunLease)> {
    let member = match memberships(s, caller, &run).await {
        Ok(m) => m,
        Err(r) => return Ok(r),
    };
    let reject = matches!(body.decision, ApprovalDecision::Reject);
    let decision = if reject { "reject" } else { "approve" };
    crate::audit::note(|n| n.detail("decision", decision));
    let note = body.note.as_ref();
    let decided = decide(&mut run, reject, &caller.user, &member, note);
    if matches!(decided, Ok(true)) {
        return start_approved(s, snapshot, caller, run, lease).await;
    }
    let Ok(guard) = s.guard_permissions(snapshot).await else {
        return Err((Unanswered::Moved, lease));
    };
    if let Err(e) = lease.save_authorized(&run, snapshot, &guard).await {
        return Ok(unavailable(e));
    }
    Ok(match decided {
        Err(_) => problem(
            StatusCode::FORBIDDEN,
            "not-an-approver",
            "this caller cannot approve this run",
        ),
        Ok(_) => run_response(s, caller, &run).await,
    })
}

async fn locked_visible_run(
    s: &Arc<AppState>,
    caller: &crate::access::Caller,
    id: &str,
) -> Result<(Run, storage::RunLease), Response> {
    visible_run(s, caller, id).await?;
    let lease = storage::lease(s, id)
        .await
        .map_err(unavailable)?
        .ok_or_else(busy)?;
    let run = visible_run(s, caller, id).await?;
    Ok((run, lease))
}

/// Where the portal's forge says who people are (`forges[].identity: true`), a dev server's
/// header sign-in is only a claim: it may read runs, but not request, approve, reject or cancel.
fn claim_only(s: &AppState, caller: &crate::access::Caller) -> Option<Response> {
    let forge = s.manifest.forges.iter().find(|f| f.identity)?;
    (caller.method == "dev").then(|| {
        problem(
            StatusCode::FORBIDDEN,
            "identity-from-forge",
            format!(
                "this portal takes who you are from your own token on {} (identity: true), and a dev server only takes your word for it: run seikika run --identity-token-file <file> in the checkout, or serve with token or OIDC sign-in",
                forge.url
            ),
        )
    })
}

/// A person signed in through a proxy or OIDC, or on a dev server; never a token or MCP (D57).
fn interactive(s: &AppState, caller: &crate::access::Caller) -> bool {
    match caller.method {
        "iap" | "oidc" | "session" => true,
        "dev" => s.config.auth_mode == "dev",
        _ => false,
    }
}

/// Records one approval or rejection on `run`, under the runs lock. `Ok(true)` when it was the
/// last approval the rule needed: the run moves out of `awaiting_approval` here, so a second
/// approval can't start it twice.
fn decide(
    run: &mut Run,
    reject: bool,
    user: &str,
    member: &[String],
    note: Option<&String>,
) -> Result<bool, String> {
    run.decide(&lifecycle::timestamp(), reject, user, member, note)
}

/// The pending approvers (users, or groups) the caller counts as. Without an authorization model
/// nobody is known to be in a group, so a group approver can't be satisfied: an approval must not
/// mean "anyone".
async fn memberships(
    s: &AppState,
    caller: &crate::access::Caller,
    run: &Run,
) -> Result<Vec<String>, Response> {
    let mut member = Vec::new();
    for g in run
        .pending_approvers()
        .iter()
        .flat_map(|a| a.split('|').map(str::to_owned).collect::<Vec<_>>())
    {
        let counts = g.eq_ignore_ascii_case(&caller.user)
            || (s.authz.is_some()
                && g.starts_with("group:")
                && s.allowed(caller, "member", &g).await?);
        if counts {
            member.push(g);
        }
    }
    Ok(member)
}

/// Start a run its last approval released, if it is still the run that was approved.
async fn start_approved(
    s: &Arc<AppState>,
    snapshot: &Arc<Published>,
    caller: &crate::access::Caller,
    mut run: Run,
    mut lease: storage::RunLease,
) -> Result<Response, (Unanswered, storage::RunLease)> {
    // Re-prepare against today's facts: an approval does not freeze a stale preview.
    let rb = RunBody {
        entity: Some(run.entity.clone()),
        inputs: run.inputs.clone(),
        confirm_token: None,
    };
    let reader = match s.reader(&run.requested_by).await {
        Ok(reader) => reader,
        Err(r) => return Err((Unanswered::Refused(r), lease)),
    };
    let requester = crate::access::Caller {
        user: run.requested_by.clone(),
        reader,
        ..caller.clone()
    };
    let result = prepared(s, snapshot, &run.requested_by, &requester, &run.action, &rb).await;
    let Ok(guard) = s.guard_permissions(snapshot).await else {
        return Err((Unanswered::Moved, lease));
    };
    let released = match result {
        // After a crash the next leader's connector takes a moment to register. Until it does,
        // nobody knows the effects, also when nobody knew them at the request.
        Ok(p) if p.blockers.is_empty() && p.preview.unreached => return Ok(unreached()),
        Ok(p) => release(served_seed(&s.manifest, &s.config.auth_mode), &p, &mut run)
            .map(|grant| (p, grant)),
        // What could not be asked refuses nothing: the approval is not recorded, and the
        // approver sends it again.
        Err(Unanswered::Refused(r)) if r.status() == StatusCode::SERVICE_UNAVAILABLE => {
            return Ok(synchronizing());
        }
        // The refusal is worded for the requester and may name what the approver may not see.
        Err(Unanswered::Refused(_)) => {
            run.fail("could not prepare the approved run again");
            None
        }
        Err(Unanswered::Moved) => return Err((Unanswered::Moved, lease)),
    };
    if let Err(e) = lease.save_authorized(&run, snapshot, &guard).await {
        return Ok(unavailable(e));
    }
    if let Some((p, grant)) = released {
        start(s, p, run.clone(), grant, lease);
    }
    Ok(run_response(s, caller, &run).await)
}

/// Release an approved run for dispatch, with the signed grant its child portal needs, if any.
/// `None` when it must not start: the run then says why.
fn release(seed: Option<String>, p: &Prepared, run: &mut Run) -> Option<Option<String>> {
    if !p.blockers.is_empty() {
        run.fail(format!("blocked after approval: {}", p.blockers.join("; ")));
        return None;
    }
    // The approvers approved a definition and its effects; if either changed since, their
    // approval is not for this run.
    let work = run.release_approved(
        &lifecycle::timestamp(),
        &p.version,
        &p.preview.effects,
        &p.approvers,
    );
    if work != lifecycle::Work::Dispatch {
        return None;
    }
    match seed.map(|seed| p.grant(run, &seed)) {
        Some(Ok(grant)) => Some(grant),
        Some(Err(e)) => {
            run.fail(format!(
                "could not sign the approvals for the child portal: {e}"
            ));
            None
        }
        None => Some(None),
    }
}

/// `POST /v1/runs/{id}/cancel` — cancel a run that has not started executing, or that waits on a
/// review or a workflow. Only the requester (or an admin) may.
pub async fn cancel(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let mut moves = Moves::default();
    let mut held = None;
    let (caller, snapshot, guard, mut run, mut lease) = loop {
        let context = action_context(&s, &headers, ActionRequest::Cancel, &moves).await;
        let (caller, snapshot) = match context {
            Ok(c) => c,
            Err(r) => return r,
        };
        let (run, lease) = match held.take() {
            // What the caller may see can have changed with the snapshot.
            Some(lease) => match visible_run(&s, &caller, &id).await {
                Ok(run) => (run, lease),
                Err(r) => return r,
            },
            None => match locked_visible_run(&s, &caller, &id).await {
                Ok(pair) => pair,
                Err(r) => return r,
            },
        };
        if !can_cancel(&caller, &run) {
            return problem(
                StatusCode::FORBIDDEN,
                "forbidden",
                "only the requester can cancel a run",
            );
        }
        if !run.cancellable() {
            return problem(
                StatusCode::CONFLICT,
                "not-cancellable",
                format!("run {id} is {}", run.state),
            );
        }
        if let Ok(guard) = s.guard_permissions(&snapshot).await {
            break (caller, snapshot, guard, run, lease);
        }
        held = Some(lease);
        if !moves.again(&s, &snapshot).await {
            return synchronizing();
        }
    };
    let dispatched = (run.state == "dispatched").then(|| run.clone());
    run.cancel(&lifecycle::timestamp(), &caller.user);
    if let Err(e) = lease.save_authorized(&run, &snapshot, &guard).await {
        return unavailable(e);
    }
    if let Some(prior) = dispatched {
        let executor = executor_of(&s, &prior);
        let st = s.clone();
        let task = tokio::task::spawn_blocking(move || {
            HubLine::scoped(&st, || {
                executor?
                    .cancel(&prior, &cwd())
                    .map(|r| r.unwrap_or_else(|e| format!("the executor was not stopped: {e}")))
            })
        });
        drop(guard);
        let note = task.await.ok().flatten();
        if let Some(note) = note {
            run.events.last_mut().expect("cancel event").note = Some(note);
            if let Err(e) = lease.save_again(&run).await {
                return unavailable(e);
            }
        }
        // The run is cancelled, whatever was published meanwhile: say so.
        return Json(run_doc(&run)).into_response();
    }
    Json(run_doc(&run)).into_response()
}

/// States in which a run waits on the world and is looked at again.
const WAITING: [&str; 4] = ["proposed", "dispatched", "executor_succeeded", "verifying"];

/// Re-check one waiting run now; `true` when it changed.
fn recheck_one(s: &Arc<AppState>, run: &mut Run) -> bool {
    // Any other state belongs to the thread still executing the run.
    if !WAITING.contains(&run.state.as_str()) {
        return false;
    }
    let Some(p) = s.snapshot() else {
        return false;
    };
    let all = federation::offered(&s.manifest, &p.derived);
    let Some(off) = all.iter().find(|o| {
        o.action.name == run.action && o.entity.as_ref().is_none_or(|e| e == &run.entity)
    }) else {
        return false;
    };
    let Ok(exec) = off.executor(&program()) else {
        return false;
    };
    let mut obs = Served::new(s);
    lifecycle::recheck(
        run,
        exec.as_ref(),
        off.action.expect.as_ref(),
        &s.manifest.policies,
        &mut obs,
        &cwd(),
    )
}

/// The executor a run's action has now, if it is still offered.
fn executor_of(s: &Arc<AppState>, run: &Run) -> Option<Arc<dyn seikika_exec::executor::Executor>> {
    let p = s.snapshot()?;
    federation::offered(&s.manifest, &p.derived)
        .iter()
        .find(|o| {
            o.action.name == run.action && o.entity.as_ref().is_none_or(|e| e == &run.entity)
        })?
        .executor(&program())
        .ok()
}

/// `POST /v1/runs/{id}/verify` — look again now at a run waiting on a merge, a workflow or a
/// child portal, instead of waiting for the next background check.
pub async fn verify(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (caller, _, guard) = match guarded(&s, &headers, ActionRequest::Verify).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let run = match visible_run(&s, &caller, &id).await {
        Ok(run) => run,
        Err(r) => return r,
    };
    // Observation can itself publish new facts. Release the caller's fence
    // once the same reconciliation used by the background worker is scheduled.
    let state = s.clone();
    let task = tokio::spawn(async move { recheck(&state, run).await });
    drop(guard);
    if let Err(e) = task.await.unwrap_or_else(|e| Err(e.to_string())) {
        return unavailable(e);
    }
    // Answer from what is published now, for what the caller may see now.
    let (caller, _, _guard) = match guarded(&s, &headers, ActionRequest::Verify).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    match visible_run(&s, &caller, &id).await {
        Ok(run) => run_response(&s, &caller, &run).await,
        Err(r) => r,
    }
}

async fn recheck(s: &Arc<AppState>, run: Run) -> Result<Run, String> {
    if !WAITING.contains(&run.state.as_str()) {
        return Ok(run);
    }
    let _executing = control::Executing::start(s);
    let Some(mut lease) = storage::lease(s, &run.id).await? else {
        return Ok(run);
    };
    let mut current = storage::get(s, &run.id).await?.ok_or("missing run")?;
    let state = s.clone();
    let (changed, current) = tokio::task::spawn_blocking(move || {
        let st = state.clone();
        HubLine::scoped(&st, || (recheck_one(&state, &mut current), current))
    })
    .await
    .map_err(|e| e.to_string())?;
    if changed {
        lease.save(&current).await?;
    }
    Ok(current)
}

/// Reconcile waiting runs and abandoned workers without automatically replaying effects.
pub async fn runs_loop(s: Arc<AppState>) {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let result = async {
            for r in storage::records(&s, true).await? {
                recover_interrupted(&s, &r).await?;
                recheck(&s, r).await?;
            }
            Ok::<(), String>(())
        }
        .await;
        if let Err(e) = result {
            tracing::error!(error=%e,"action reconciliation failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_request_accepts_only_known_decisions() {
        for body in [
            json!({}),
            json!({"decision":"approve"}),
            json!({"decision":"reject"}),
        ] {
            assert!(serde_json::from_value::<ApprovalBody>(body).is_ok());
        }
        for decision in [json!("rejcet"), json!(""), Value::Null] {
            assert!(serde_json::from_value::<ApprovalBody>(json!({"decision":decision})).is_err());
        }
    }

    #[test]
    fn a_restart_fails_only_runs_whose_executor_it_cut_off() {
        let run = |state: &str, executor: &str| -> Run {
            serde_json::from_value(json!({"id": "run_1", "action": "a", "action_version": "v",
                "entity": "repository:x", "inputs": {}, "requested_by": "user:ann", "via": "api",
                "portal": "org", "executor": executor, "snapshot": "", "effects": [],
                "approval": {"required": false, "approvers": []}, "state": state, "events": [],
                "outputs": {}}))
            .unwrap()
        };
        for st in ["previewed", "confirmed", "approved", "running"] {
            let mut r = run(st, "command");
            assert!(interrupted(&mut r));
            assert_eq!(r.state, "failed");
            assert!(r.error.unwrap().contains("effect is unknown"));
        }
        for (st, ex) in [
            ("awaiting_approval", "command"),
            ("proposed", "change"),
            ("dispatched", "github-workflow"),
            ("dispatched", "gitlab-pipeline"),
            ("verifying", "command"),
            ("succeeded", "command"),
        ] {
            let mut r = run(st, ex);
            assert!(!interrupted(&mut r), "{st} {ex}");
            assert_eq!(r.state, st);
        }
    }
}
