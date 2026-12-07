//! `seikika-dx serve`: the only holder of the DX credential. CI jobs present an OIDC ID token
//! minted for this service (workload identity federation) instead of a shared secret. The token
//! decides who is publishing; the policy decides whether they may; the report must agree with the
//! token; the store applies the schema contract. The same binary publishes directly in CI, so a
//! team moves from one to the other by changing a URL.
//!
//! | Route | Who | What |
//! |---|---|---|
//! | `POST /v1/publications` | a publisher | Store the report in the body |
//! | `GET /v1/publications/{portal}?publisher=ID` | a reader | That publisher's newest report, byte for byte |
//! | `GET /v1/audit` | a reader | Every current publication checked against its rows |
//! | `GET /healthz` | anyone | The process is up |
//! | `GET /readyz` | anyone | The database is reachable and admits this client |

use crate::db::{Error, Published, Store};
use crate::policy::Policy;
use crate::report::{self, Invalid, MAX_REPORT, Publication};
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use seikika_identity::{Claim, PortalId, Refused, Verifier};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long one request may take once its headers are in, reading its body included.
const DEADLINE: Duration = Duration::from_secs(120);
/// How long requests in flight may run after SIGTERM: Cloud Run kills an instance 10 s after it.
const DRAIN: Duration = Duration::from_secs(8);

/// How the service bounds its clients.
#[derive(Debug, Clone, Copy)]
pub struct Serving {
    /// Client connections open at once; more are closed as they arrive.
    pub connections: usize,
    /// How long a client may take to send a request's headers.
    pub header_timeout: Duration,
}

/// What the service holds.
pub struct App {
    /// Who may publish and read.
    pub policy: Policy,
    /// Verifies presented tokens against the policy's issuers.
    pub verifier: Arc<Verifier>,
    /// The database, which only the service can reach.
    pub store: Store,
    /// Requests counted per caller in the current minute.
    windows: Mutex<HashMap<String, (Instant, u32)>>,
}

impl App {
    /// The service, with nothing counted yet.
    pub fn new(policy: Policy, verifier: Arc<Verifier>, store: Store) -> Self {
        App {
            policy,
            verifier,
            store,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Count one request by `claim`, or refuse it with 429 until its minute is over. Identities
    /// the policy does not name are not counted: the policy refuses them next, and counting them
    /// would let any repository that can mint a token grow the table.
    fn admit(&self, claim: &Claim) -> Result<(), Answer> {
        if !self.policy.names(claim) {
            return Ok(());
        }
        let minute = Duration::from_secs(60);
        let most = self.policy.limits.requests_per_minute;
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());
        let (start, count) = windows
            .entry(claim.id.to_string())
            .or_insert((Instant::now(), 0));
        if start.elapsed() >= minute {
            (*start, *count) = (Instant::now(), 0);
        }
        if *count >= most {
            let wait = minute.saturating_sub(start.elapsed());
            let mut a = answer(
                StatusCode::TOO_MANY_REQUESTS,
                "limited",
                format!(
                    "over {most} requests a minute; try again in {} s",
                    wait.as_secs().max(1)
                ),
            )
            .by(claim);
            a.retry = Some(wait);
            return Err(a);
        }
        *count += 1;
        Ok(())
    }
}

/// The routes, for `serve` and for tests.
pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok\n" }))
        .route("/readyz", get(ready))
        .route("/v1/publications", post(publish))
        .route("/v1/publications/{portal}", get(read))
        .route("/v1/audit", get(audit))
        .layer(axum::middleware::from_fn(tag))
        .with_state(app)
}

tokio::task_local! {
    /// The id of the request being answered, for its log line.
    static REQUEST: String;
}

/// The response header and log field that identify one request.
const REQUEST_ID: &str = "x-request-id";

/// The caller's request id, if it is a short plain token, or a new one: unique within this
/// process and, by its start time, across instances.
fn request_id(headers: &HeaderMap) -> String {
    static START: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
    });
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    headers
        .get(REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (1..=64).contains(&v.len())
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        })
        .map_or_else(
            || {
                let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                format!("{:016x}-{n:x}", *START)
            },
            str::to_owned,
        )
}

/// Give each request an id: in its log line and in the `x-request-id` of its answer, so a
/// failed CI step can be matched to the proxy's log.
async fn tag(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let id = request_id(request.headers());
    let mut response = REQUEST.scope(id.clone(), next.run(request)).await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        response.headers_mut().insert(REQUEST_ID, v);
    }
    response
}

/// An answer: a status, a JSON body and a line in the log.
struct Answer {
    status: StatusCode,
    body: Value,
    who: Option<String>,
    /// When to try again, for 429 and 503.
    retry: Option<Duration>,
}

fn answer(status: StatusCode, outcome: &str, message: impl Into<String>) -> Answer {
    Answer {
        status,
        body: json!({"outcome": outcome, "message": message.into()}),
        who: None,
        retry: None,
    }
}

impl Answer {
    fn by(mut self, claim: &Claim) -> Self {
        self.who = Some(claim.id.to_string());
        self
    }
}

/// Log one request as a JSON line on stderr: never the token, never the database's URL.
fn log(route: &str, started: Instant, status: StatusCode, who: Option<&str>, message: &str) {
    let line = json!({
        "at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default(),
        "route": route,
        "request": REQUEST.try_with(Clone::clone).ok(),
        "status": status.as_u16(),
        "publisher": who,
        "ms": started.elapsed().as_millis() as u64,
        "message": message,
    });
    eprintln!("{line}");
}

fn respond(route: &str, started: Instant, a: Answer) -> Response {
    let message = a.body["message"].as_str().unwrap_or_default().to_owned();
    log(route, started, a.status, a.who.as_deref(), &message);
    let mut r = (a.status, axum::Json(a.body)).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if a.status == StatusCode::UNAUTHORIZED {
        r.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    if let Some(retry) = a.retry {
        r.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from(retry.as_secs().max(1)),
        );
    }
    r
}

/// The verified claim of the bearer token, counted against its limit, or the answer refusing
/// it: 401 for a token that is not good here, 503 when the issuer's keys cannot be had, 429 over
/// the limit.
async fn caller(app: &App, headers: &HeaderMap) -> Result<Claim, Answer> {
    let claim = verified(app, headers).await?;
    app.admit(&claim)?;
    Ok(claim)
}

async fn verified(app: &App, headers: &HeaderMap) -> Result<Claim, Answer> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            answer(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "send an OIDC ID token for this service as `Authorization: Bearer TOKEN`",
            )
        })?
        .to_owned();
    // Fetching an issuer's keys blocks; keep it off the runtime's workers.
    let verifier = Arc::clone(&app.verifier);
    tokio::task::spawn_blocking(move || verifier.verify(&token))
        .await
        .map_err(|e| answer(StatusCode::INTERNAL_SERVER_ERROR, "failed", e.to_string()))?
        .map_err(|e| match e {
            Refused::Invalid(m) => answer(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                format!("the token: {m}"),
            ),
            Refused::Unavailable(m, retry) => {
                let mut a = answer(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "unavailable",
                    format!("the token cannot be checked now: {m}"),
                );
                a.retry = Some(retry);
                a
            }
        })
}

fn store_error(e: Error) -> Answer {
    match e {
        Error::Refused(m) if m.contains("has published no portal") => {
            answer(StatusCode::NOT_FOUND, "refused", m)
        }
        Error::Refused(m) => answer(StatusCode::CONFLICT, "refused", m),
        Error::Failed(m) => answer(StatusCode::BAD_GATEWAY, "failed", m),
    }
}

async fn within<T>(work: impl Future<Output = Result<T, Answer>>) -> Result<T, Answer> {
    tokio::time::timeout(DEADLINE, work)
        .await
        .unwrap_or_else(|_| {
            Err(answer(
                StatusCode::GATEWAY_TIMEOUT,
                "failed",
                format!("the request took over {} s", DEADLINE.as_secs()),
            ))
        })
}

async fn publish(State(app): State<Arc<App>>, headers: HeaderMap, body: Body) -> Response {
    let started = Instant::now();
    let a = within(async {
        // Who first, so an unauthenticated caller's body is never read.
        let claim = caller(&app, &headers).await?;
        // A declared length over the cap is refused before any of the body is read.
        let declared = headers
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        if declared.is_some_and(|n| n > MAX_REPORT as u64) {
            return Err(answer(
                StatusCode::PAYLOAD_TOO_LARGE,
                "refused",
                format!("the report is over {MAX_REPORT} bytes"),
            )
            .by(&claim));
        }
        let bytes = axum::body::to_bytes(body, MAX_REPORT)
            .await
            .map_err(|_| {
                answer(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "refused",
                    format!("the report is over {MAX_REPORT} bytes, or was cut off"),
                )
                .by(&claim)
            })?
            .to_vec();
        let invalid = |e: Invalid, claim: &Claim| match e {
            Invalid::Malformed(m) => answer(StatusCode::BAD_REQUEST, "malformed", m).by(claim),
            Invalid::Refused(m) => answer(StatusCode::UNPROCESSABLE_ENTITY, "refused", m).by(claim),
        };
        let parsed = report::parse(&bytes).map_err(|e| invalid(e, &claim))?;
        let said = report::publisher(&parsed).map_err(|e| invalid(e, &claim))?;
        let portal = parsed["publication"]["portal"].as_str().unwrap_or_default();
        app.policy
            .may_publish(&claim, portal)
            .map_err(|e| answer(StatusCode::FORBIDDEN, "forbidden", e).by(&claim))?;
        report::agrees(said.as_ref(), &claim).map_err(|e| invalid(e, &claim))?;
        // The token, verified here, decides every column; the report only had to agree.
        let p = Publication::new(bytes, &parsed, &claim).map_err(|e| invalid(e, &claim))?;
        let done = app
            .store
            .publish(&p, app.policy.keep)
            .await
            .map_err(|e| store_error(e).by(&claim))?;
        let key = json!({"publisher": p.publisher.to_string(), "portal": p.portal,
                         "generation": p.generation, "attempt": p.attempt});
        let (status, outcome, message) = match done {
            Published::Stored { levels, outcomes } => (
                StatusCode::CREATED,
                "published",
                format!(
                    "published {} as {} ({}) generation {} attempt {}: {levels} levels, \
                     {outcomes} rule outcomes",
                    p.portal, p.publisher, p.via, p.generation, p.attempt
                ),
            ),
            Published::Already => (
                StatusCode::OK,
                "already",
                format!(
                    "{} generation {} attempt {} was already published with this report",
                    p.portal, p.generation, p.attempt
                ),
            ),
            Published::Stale(why) => (StatusCode::OK, "stale", format!("not published: {why}")),
        };
        let mut a = answer(status, outcome, message).by(&claim);
        a.body["publication"] = key;
        Ok(a)
    })
    .await
    .unwrap_or_else(|a| a);
    respond("publish", started, a)
}

async fn read(
    State(app): State<Arc<App>>,
    Path(portal): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let started = Instant::now();
    let result = within(async {
        let claim = caller(&app, &headers).await?;
        app.policy
            .may_read(&claim)
            .map_err(|e| answer(StatusCode::FORBIDDEN, "forbidden", e).by(&claim))?;
        if !report::portal_name(&portal) {
            return Err(
                answer(StatusCode::BAD_REQUEST, "malformed", "not a portal name").by(&claim),
            );
        }
        let publisher: PortalId = query
            .get("publisher")
            .ok_or("name ?publisher=")
            .and_then(|p| p.parse().map_err(|_| "not a portal identity"))
            .map_err(|e| answer(StatusCode::BAD_REQUEST, "malformed", e).by(&claim))?;
        let (generation, bytes) = app
            .store
            .read(&portal, &publisher)
            .await
            .map_err(|e| store_error(e).by(&claim))?;
        Ok((claim, generation, bytes))
    })
    .await;
    match result {
        Ok((claim, generation, bytes)) => {
            log(
                "read",
                started,
                StatusCode::OK,
                Some(&claim.id.to_string()),
                &format!("{portal} generation {generation}"),
            );
            let digest = report::sha256(&bytes);
            let mut r = (StatusCode::OK, bytes).into_response();
            let h = r.headers_mut();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            if let Ok(v) = HeaderValue::from_str(&digest) {
                h.insert("x-seikika-sha256", v);
            }
            if let Ok(v) = HeaderValue::from_str(&generation.to_string()) {
                h.insert("x-seikika-generation", v);
            }
            r
        }
        Err(a) => respond("read", started, a),
    }
}

async fn audit(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let started = Instant::now();
    let a = within(async {
        let claim = caller(&app, &headers).await?;
        app.policy
            .may_read(&claim)
            .map_err(|e| answer(StatusCode::FORBIDDEN, "forbidden", e).by(&claim))?;
        let (ok, problems) = app
            .store
            .audit()
            .await
            .map_err(|e| store_error(e).by(&claim))?;
        let mut a = answer(
            StatusCode::OK,
            if problems.is_empty() {
                "ok"
            } else {
                "problems"
            },
            format!(
                "{} problem(s) in {} current publication(s)",
                problems.len(),
                ok.len() + problems.len()
            ),
        )
        .by(&claim);
        a.body["ok"] = json!(ok);
        a.body["problems"] = json!(problems);
        Ok(a)
    })
    .await
    .unwrap_or_else(|a| a);
    respond("audit", started, a)
}

async fn ready(State(app): State<Arc<App>>) -> Response {
    match tokio::time::timeout(Duration::from_secs(10), app.store.ready()).await {
        Ok(Ok(())) => (StatusCode::OK, "ready\n").into_response(),
        Ok(Err(e)) => (StatusCode::SERVICE_UNAVAILABLE, format!("{e}\n")).into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "the database did not answer\n",
        )
            .into_response(),
    }
}

/// Serve until SIGTERM or Ctrl-C, then let requests in flight finish for up to `DRAIN`: Cloud
/// Run and Kubernetes send SIGTERM before they stop an instance. At most `serving.connections`
/// are open at once; a client that takes over `serving.header_timeout` to send a request's
/// headers is cut off.
pub async fn run(app: Arc<App>, listen: &str, serving: Serving) -> Result<(), String> {
    use hyper_util::rt::{TokioIo, TokioTimer};
    use hyper_util::server::graceful::GracefulShutdown;
    use hyper_util::service::TowerToHyperService;

    let connections = serving.connections;
    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .map_err(|e| format!("listening on {listen}: {e}"))?;
    let at = listener.local_addr().map_err(|e| e.to_string())?;
    eprintln!(
        "{}",
        json!({"route": "start", "listen": at.to_string(), "audience": app.verifier.audience(),
               "publishers": app.policy.publishers.len(), "readers": app.policy.readers.len(),
               "connections": connections})
    );
    let mut http = hyper::server::conn::http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(serving.header_timeout)
        .keep_alive(true);
    let open = Arc::new(tokio::sync::Semaphore::new(connections.max(1)));
    let graceful = GracefulShutdown::new();
    let service = TowerToHyperService::new(router(app));
    let stop = stopped();
    tokio::pin!(stop);
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let stream = match accepted {
                    Ok((stream, _)) => stream,
                    Err(e) => {
                        // Out of file descriptors, say: let some connections close first.
                        eprintln!("{}", json!({"route": "accept", "message": e.to_string()}));
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                // Over the limit, the connection is closed at once; the platform retries elsewhere.
                let Ok(permit) = Arc::clone(&open).try_acquire_owned() else {
                    eprintln!("{}", json!({"route": "accept", "status": 503,
                                          "message": "too many open connections"}));
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let conn = http.serve_connection(TokioIo::new(stream), service.clone());
                let conn = graceful.watch(conn);
                tokio::spawn(async move {
                    let _ = conn.await;
                    drop(permit);
                });
            }
            () = &mut stop => break,
        }
    }
    // Refuse new connections at once rather than leave them waiting in the backlog.
    drop(listener);
    eprintln!("{}", json!({"route": "stop", "message": "draining"}));
    tokio::select! {
        () = graceful.shutdown() => Ok(()),
        () = tokio::time::sleep(DRAIN) => {
            eprintln!("{}", json!({"route": "stop", "message": format!(
                "requests still open after {} s were cut off", DRAIN.as_secs())}));
            Ok(())
        }
    }
}

/// SIGTERM or Ctrl-C.
async fn stopped() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        else {
            let _ = ctrl_c.await;
            return;
        };
        tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_keeps_a_plain_id_and_gets_a_new_one_otherwise() {
        let with = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(REQUEST_ID, HeaderValue::from_str(v).unwrap());
            request_id(&h)
        };
        assert_eq!(with("ci-1234.5_a"), "ci-1234.5_a");
        for bad in ["a b", "a\"b", &"x".repeat(65), ""] {
            let id = with(bad);
            assert_ne!(id, bad);
            assert!(
                id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'),
                "{id}"
            );
        }
        let (a, b) = (request_id(&HeaderMap::new()), request_id(&HeaderMap::new()));
        assert_ne!(a, b);
    }
}
