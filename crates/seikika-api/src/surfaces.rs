//! Surfaces: other products' APIs, each answered by its own program behind `/x/<name>/`
//! (D01M96X8TGAM7WXTFXRARRX1PCQ, docs/design/surfaces.md). Core knows no product. It starts each
//! declared surface, learns the loopback address it listens on, and for each request:
//!
//! 1. authenticates the caller with core's own methods (`AppState::person`);
//! 2. mints a credential that reads `/v1` as that caller ([`Authenticator::delegate`]) and
//!    revokes it when the response ends;
//! 3. forwards the request without the caller's credentials or cookies, adding the credential,
//!    the caller's `user:` id and the surface's key;
//! 4. returns the answer sandboxed, so a surface cannot run script on the portal's origin.
//!
//! The protocol a surface program follows is in docs/design/surfaces.md §3.
//!
//! [`Authenticator::delegate`]: seikika_authz::authn::Authenticator::delegate

mod exchange;

use crate::routes::problem;
use crate::state::AppState;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use futures_util::StreamExt;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

/// The surface protocol this server speaks (`SEIKIKA_SURFACE_PROTOCOL`).
pub const PROTOCOL: &str = "v1";
/// How long a surface has to say where it listens.
const READY_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a surface has to answer one request; its credential lives this long at most.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// The largest request body passed to a surface that sets no `maxRequestMiB`.
const MAX_REQUEST_MIB: u8 = 1;
/// The header that carries the surface's key, so it answers only core. Core sets it, and the
/// next three, on every forwarded request; a caller's own copies are dropped.
pub const KEY_HEADER: &str = "seikika-surface-key";
/// The header that carries the caller's `user:` id.
pub const USER_HEADER: &str = "seikika-user";
/// The header that says what the caller's token is limited to, for a surface that keeps data of its
/// own. Left out when the token, or the session, has no limit.
pub const SCOPE_HEADER: &str = "seikika-scope";
/// The header that carries the mount, such as `/x/backstage`.
pub const PREFIX_HEADER: &str = "x-forwarded-prefix";

/// The surfaces that are listening, by name.
#[derive(Default)]
pub struct Surfaces {
    live: Mutex<BTreeMap<String, Live>>,
    exchanges: Mutex<BTreeMap<String, Arc<exchange::Exchange>>>,
}

#[derive(Clone)]
struct Live {
    addr: SocketAddr,
    key: String,
}

impl Surfaces {
    fn get(&self, name: &str) -> Option<Live> {
        self.live.lock().ok()?.get(name).cloned()
    }

    fn set(&self, name: &str, live: Option<Live>) {
        if let Ok(mut all) = self.live.lock() {
            match live {
                Some(l) => all.insert(name.to_owned(), l),
                None => all.remove(name),
            };
        }
    }

    /// Whether the named surface is listening.
    pub fn is_live(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
}

/// The `/v1` address a surface reaches core at: the listener's, on loopback when the server
/// listens on every interface.
pub fn api_url(listening: SocketAddr) -> String {
    let ip = match listening.ip() {
        std::net::IpAddr::V4(ip) if ip.is_unspecified() => std::net::Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(ip) if ip.is_unspecified() => std::net::Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    format!("http://{}", SocketAddr::new(ip, listening.port()))
}

/// Start a supervisor for every declared surface (unless `SEIKIKA_SURFACES=off`).
pub fn spawn(s: &Arc<AppState>, api: String) {
    if std::env::var("SEIKIKA_SURFACES").is_ok_and(|v| v == "off") {
        if !s.manifest.surfaces.is_empty() {
            tracing::info!("surfaces disabled (SEIKIKA_SURFACES=off)");
        }
        return;
    }
    for surface in s.manifest.surfaces.clone() {
        let (state, api) = (s.clone(), api.clone());
        tokio::spawn(async move {
            let (name, of) = (surface.name.clone(), state.clone());
            // Finding a secret can call a remote service, so it stays off the async workers.
            let found = tokio::task::spawn_blocking(move || prepare(&of, &surface)).await;
            if let Ok((program, config)) = found {
                supervise(state, name, program, config, api).await;
            }
        });
    }
}

/// The program and the resolved configuration of a surface, once its token exchange is set up.
fn prepare(
    s: &AppState,
    surface: &seikika_model::manifest::Surface,
) -> (String, serde_json::Value) {
    if let Some(config) = &surface.token_exchange {
        match exchange::Exchange::from_config(&s.manifest.portal.name, &surface.name, config) {
            Ok(exchange) => {
                if let Ok(mut exchanges) = s.surfaces.exchanges.lock() {
                    exchanges.insert(surface.name.clone(), Arc::new(exchange));
                }
            }
            Err(error) => {
                tracing::error!(surface = %surface.name, error, "surface token exchange unavailable");
            }
        }
    }
    let program = program_of(surface);
    let config = crate::connectors::resolve_config(
        &surface.name,
        surface.config.as_ref().unwrap_or(&serde_json::Value::Null),
    );
    (program, config)
}

/// The program that `serve` starts for this surface.
pub fn program_of(surface: &seikika_model::manifest::Surface) -> String {
    surface
        .resolved_package
        .clone()
        .unwrap_or_else(|| crate::connectors::program_for(&surface.package, "seikika-surface-"))
}

/// Start `program` with `config` as `serve` would, without confinement, and stop it once it
/// says where it listens. The error ends with the last line it printed to standard error. No
/// portal answers at its `SEIKIKA_API_URL`.
pub async fn check(program: &str, config: &serde_json::Value) -> Result<(), String> {
    use tokio::io::AsyncReadExt;
    let key = new_key().map_err(|e| format!("no key: {e}"))?;
    let mut child = command(program, config, "http://127.0.0.1:9", &key)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start: {e}"))?;
    let errors = child.stderr.take().ok_or("no stderr")?;
    // Read while it runs, so that a talkative program does not wait for a full pipe.
    let said = tokio::spawn(async move {
        let mut said = Vec::new();
        let _ = errors.take(MAX_LINE).read_to_end(&mut said).await;
        String::from_utf8_lossy(&said).into_owned()
    });
    let failed = match listening(&mut child).await {
        Ok(_) => {
            let _ = child.kill().await;
            return Ok(());
        }
        Err(e) => e,
    };
    // A process that it started can hold the pipe open.
    let said = tokio::time::timeout(Duration::from_secs(1), said).await;
    let said = said.ok().and_then(Result::ok).unwrap_or_default();
    match said.lines().rev().find(|line| !line.trim().is_empty()) {
        Some(last) => Err(format!("{failed}: {}", last.trim())),
        None => Err(failed),
    }
}

/// How a surface is started: the four variables of the protocol, and none of the portal's own.
fn command(
    program: &str,
    config: &serde_json::Value,
    api: &str,
    key: &str,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(program);
    command
        .env_clear()
        .envs(crate::connectors::connector_env())
        .env("SEIKIKA_SURFACE_PROTOCOL", PROTOCOL)
        .env("SEIKIKA_SURFACE_CONFIG", config.to_string())
        .env("SEIKIKA_SURFACE_KEY", key)
        .env("SEIKIKA_API_URL", api)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// Wait until the surface says where it listens, and stop it when it does not.
async fn listening(
    child: &mut tokio::process::Child,
) -> Result<(SocketAddr, BufReader<tokio::process::ChildStdout>), String> {
    let mut lines = BufReader::new(child.stdout.take().ok_or("no stdout")?);
    let first = tokio::time::timeout(READY_TIMEOUT, capped_line(&mut lines)).await;
    let addr = match first {
        Ok(Ok(Some(line))) => ready_address(&line),
        Ok(Ok(None)) => Err("it exited before saying where it listens".into()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!(
            "it did not say where it listens within {}s",
            READY_TIMEOUT.as_secs()
        )),
    };
    if addr.is_err() {
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
    Ok((addr?, lines))
}

fn new_key() -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The address in a surface's ready line, if it is one and on loopback: core sends credentials
/// to it, so it must not leave the machine.
fn ready_address(line: &str) -> Result<SocketAddr, String> {
    let v: serde_json::Value =
        serde_json::from_str(line).map_err(|_| "its first line is not JSON".to_owned())?;
    if v["type"] != "ready" {
        return Err("its first line is not {\"type\":\"ready\",…}".into());
    }
    if v["protocol"] != PROTOCOL {
        return Err(format!(
            "it speaks surface protocol {}, and this server {PROTOCOL}",
            v["protocol"]
        ));
    }
    let addr: SocketAddr = v["listen"]
        .as_str()
        .and_then(|a| a.parse().ok())
        .ok_or("listen is not an address such as 127.0.0.1:7007")?;
    if !addr.ip().is_loopback() {
        return Err(format!("listen {addr} is not a loopback address"));
    }
    if addr.port() == 0 {
        return Err(format!("listen {addr} names no port: print the port bound"));
    }
    Ok(addr)
}

async fn supervise(
    s: Arc<AppState>,
    name: String,
    program: String,
    config: serde_json::Value,
    api: String,
) {
    let mut backoff = seikika_connect::core::backoff::Backoff::default();
    let jitter = || {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        u64::from(n).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    };
    loop {
        let started = tokio::time::Instant::now();
        let ended = run_once(&s, &name, &program, &config, &api).await;
        s.surfaces.set(&name, None);
        let wait = Duration::from_millis(
            backoff.next_delay(started.elapsed().as_millis() as u64, jitter()),
        );
        match ended {
            Ok(Some(status)) => {
                tracing::warn!(surface = %name, %status, ?wait, "surface exited; restarting")
            }
            Ok(None) => return,
            Err(e) => {
                tracing::error!(surface = %name, program = %program, error = %e, ?wait, "surface failed; restarting")
            }
        }
        tokio::time::sleep(wait).await;
    }
}

/// Run the surface until it exits: `Ok(None)` when it must not be restarted (confinement
/// refused it), `Ok(Some(status))` when it exited, `Err` when it never became ready.
async fn run_once(
    s: &AppState,
    name: &str,
    program: &str,
    config: &serde_json::Value,
    api: &str,
) -> Result<Option<std::process::ExitStatus>, String> {
    let key = new_key().map_err(|e| format!("no key: {e}"))?;
    let own = format!("surface-{name}");
    let files = crate::connectors::files_of(s, &own, config).await;
    let files = files.map_err(|e| format!("cannot start: {e}"))?;
    let spawned = crate::confine::spawn(
        command(program, config, api, &key).stderr(Stdio::inherit()),
        s.config.connector_confinement,
        files.as_ref(),
    );
    crate::connectors::keep_files(s, &own, files);
    let mut child = match spawned {
        Ok((child, _)) => child,
        Err(e) if crate::confine::is_refused(&e) => {
            tracing::error!(surface = %name, error = %e, "surface not started");
            return Ok(None);
        }
        Err(e) => return Err(format!("cannot start: {e}")),
    };
    let (addr, mut lines) = listening(&mut child).await?;
    tracing::info!(surface = %name, %addr, "surface listening at /x/{name}/");
    s.surfaces.set(name, Some(Live { addr, key }));
    // Later stdout lines are the surface's to say; a closed pipe is not an exit.
    let name_for_lines = name.to_owned();
    tokio::spawn(async move {
        while let Ok(Some(line)) = capped_line(&mut lines).await {
            tracing::info!(surface = %name_for_lines, "{line}");
        }
    });
    child
        .wait()
        .await
        .map(Some)
        .map_err(|e| format!("lost the process: {e}"))
}

/// The most of one stdout line core keeps; the rest of a longer line is read and dropped.
const MAX_LINE: u64 = 64 << 10;

/// The next line a surface prints, without its newline and cut at [`MAX_LINE`] bytes, so a
/// surface cannot grow core's memory by never ending a line.
async fn capped_line<R>(r: &mut R) -> std::io::Result<Option<String>>
where
    R: tokio::io::AsyncBufRead + Unpin,
{
    use tokio::io::AsyncReadExt;
    let mut line = Vec::new();
    if (&mut *r)
        .take(MAX_LINE)
        .read_until(b'\n', &mut line)
        .await?
        == 0
    {
        return Ok(None);
    }
    let mut ended = line.last() == Some(&b'\n');
    while !ended {
        let mut rest = Vec::new();
        let n = (&mut *r)
            .take(MAX_LINE)
            .read_until(b'\n', &mut rest)
            .await?;
        ended = n == 0 || rest.last() == Some(&b'\n');
    }
    while matches!(line.last(), Some(b'\n' | b'\r')) {
        line.pop();
    }
    Ok(Some(String::from_utf8_lossy(&line).into_owned()))
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            // Loopback, never through the deployment's outbound proxy.
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(REQUEST_TIMEOUT)
            .build()
            .unwrap_or_default()
    })
}

/// Hop-by-hop headers (RFC 9110 §7.6.1) and every credential core reads: none passes to a
/// surface, whose only credential is the one core mints. Core's own surface headers are dropped
/// too, so a caller cannot set them.
fn forwardable(name: &HeaderName) -> bool {
    !matches!(
        name.as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "proxy-connection"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
            | "host"
            | "content-length"
            | "authorization"
            | "cookie"
            | "x-goog-iap-jwt-assertion"
            | "cf-access-jwt-assertion"
            | "x-seikika-user"
            | "x-seikika-connector"
            | crate::signin::CSRF_HEADER
            | KEY_HEADER
            | USER_HEADER
            | SCOPE_HEADER
            | PREFIX_HEADER
    )
}

/// What of a surface's answer reaches the caller: headers that describe the content and its
/// caching, and a product's own `x-` headers. The answer is served from the portal's origin, so
/// nothing that acts on the browser passes: cookies, CORS grants, `clear-site-data`, redirects,
/// `refresh` or transport policy.
fn returnable(name: &HeaderName) -> bool {
    let name = name.as_str();
    matches!(
        name,
        "accept-ranges"
            | "age"
            | "cache-control"
            | "content-disposition"
            | "content-encoding"
            | "content-language"
            | "content-range"
            | "content-type"
            | "etag"
            | "expires"
            | "last-modified"
            | "link"
            | "retry-after"
            | "vary"
            | "www-authenticate"
    ) || (name.starts_with("x-") && !name.starts_with("x-seikika-"))
}

/// The routes that reach surfaces: `/x/{name}`, `/x/{name}/` and `/x/{name}/{*path}`. axum's
/// `{*path}` does not match an empty rest, so the bare mount has routes of its own.
pub fn routes() -> axum::Router<Arc<AppState>> {
    axum::Router::new()
        .route("/x/{name}", any(proxy))
        .route("/x/{name}/", any(proxy))
        .route("/x/{name}/{*path}", any(proxy))
}

/// Hand an authenticated request to its surface, with a credential that reads as the caller
/// until the answer ends.
async fn proxy(
    State(s): State<Arc<AppState>>,
    Path(params): Path<BTreeMap<String, String>>,
    req: Request,
) -> Response {
    let Some(name) = params.get("name") else {
        return problem(StatusCode::NOT_FOUND, "not-found", "no surface named");
    };
    let Some(model) = s.manifest.surfaces.iter().find(|x| &x.name == name) else {
        return problem(
            StatusCode::NOT_FOUND,
            "unknown-surface",
            format!("this portal declares no surface {name}"),
        );
    };
    // As on `/v1`: before the first snapshot nobody can be matched to a catalog user, and that is
    // no fault of the caller's.
    if s.snapshot().is_none() {
        return crate::routes::not_ready(&s);
    }
    let prefix = format!("/x/{name}");
    let exchange = s
        .surfaces
        .exchanges
        .lock()
        .ok()
        .and_then(|exchanges| exchanges.get(name).cloned());
    if let Some(config) = &model.token_exchange
        && req.uri().path().strip_prefix(&prefix) == Some(config.path.as_str())
        && req.method() == axum::http::Method::POST
    {
        crate::audit::note(|n| n.event = Some("surface.token"));
        return match exchange {
            Some(exchange) => exchange.issue(req).await,
            None => unavailable(name),
        };
    }
    // Its secret may still be on the way, which is no fault of the token's.
    if model.token_exchange.is_some()
        && exchange.is_none()
        && exchange::surface_bearer(req.headers()).is_some()
    {
        return unavailable(name);
    }
    let caller = match surface_caller(&s, exchange.as_deref(), req.headers()).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let limit = model.max_request_mib.unwrap_or(MAX_REQUEST_MIB);
    forward_request(&s, name, &prefix, limit, caller, req).await
}

/// Forward the request with a delegated read credential for the authenticated caller.
async fn forward_request(
    s: &AppState,
    name: &str,
    prefix: &str,
    limit: u8,
    caller: crate::access::Person,
    req: Request,
) -> Response {
    let Some(live) = s.surfaces.get(name) else {
        return unavailable(name);
    };
    // A mount spelled with escapes (`/x/ec%68o/…`) names the surface but not this prefix.
    let Some(url) = target(req.uri(), live.addr, prefix) else {
        return problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("write the surface's mount as {prefix}/"),
        );
    };
    let method = req.method().clone();
    let req_headers = req.headers().clone();
    let body = match axum::body::to_bytes(req.into_body(), usize::from(limit) << 20).await {
        Ok(b) => b,
        Err(_) => {
            return problem(
                StatusCode::PAYLOAD_TOO_LARGE,
                "body-too-large",
                format!("a request to {name} is at most {limit} MiB"),
            );
        }
    };
    let delegation = match s
        .authn
        .delegate(&caller.user, REQUEST_TIMEOUT + Duration::from_secs(30))
    {
        Ok(d) => d,
        Err(e) => {
            tracing::error!(surface = %name, error = %e, "cannot mint a surface credential");
            return problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "credentials-unavailable",
                "cannot mint a credential for the surface; try again",
            );
        }
    };
    let headers = forwarded(&req_headers, delegation.token(), &live.key, &caller, prefix);
    match client()
        .request(method, url)
        .headers(headers)
        .body(body)
        .send()
        .await
    {
        Ok(answer) => relay(answer, delegation),
        Err(e) => unreachable_surface(name, &e),
    }
}

/// Authenticate a surface token against its mount or use the portal's normal authentication.
async fn surface_caller(
    s: &AppState,
    exchange: Option<&exchange::Exchange>,
    headers: &HeaderMap,
) -> Result<crate::access::Person, Response> {
    let Some(token) = exchange::surface_bearer(headers) else {
        let caller = s.person(headers).await?;
        // A surface answers a caller, never another surface or itself.
        if caller.method == "surface" {
            return Err(problem(
                StatusCode::FORBIDDEN,
                "insufficient-scope",
                "a surface credential reads /v1 only",
            ));
        }
        return Ok(caller);
    };
    let id = exchange
        .and_then(|exchange| exchange.identity(token))
        .ok_or_else(exchange::invalid)?;
    s.person_for_identity(&id)
}

/// 503 with `Retry-After`, while a surface is starting or restarting.
fn unavailable(name: &str) -> Response {
    let mut r = problem(
        StatusCode::SERVICE_UNAVAILABLE,
        "surface-unavailable",
        format!("the {name} surface is not listening; try again"),
    );
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    r
}

/// The surface's URL for a request to `prefix` + rest: the rest (`/` when empty) and the query;
/// `None` when the path does not start with `prefix` as written.
fn target(uri: &axum::http::Uri, addr: SocketAddr, prefix: &str) -> Option<String> {
    let path = uri
        .path()
        .strip_prefix(prefix)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        .map(|rest| if rest.is_empty() { "/" } else { rest })?;
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    Some(format!("http://{addr}{path}{query}"))
}

/// The caller's headers a surface may see, and the four core sets: the credential, the
/// surface's key, the caller and the mount.
fn forwarded(
    from: &HeaderMap,
    token: &str,
    key: &str,
    caller: &crate::access::Person,
    prefix: &str,
) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (k, v) in from {
        if forwardable(k) {
            headers.append(k.clone(), v.clone());
        }
    }
    let bearer = format!("Bearer {token}");
    for (k, v) in [
        ("authorization", bearer.as_str()),
        (KEY_HEADER, key),
        (USER_HEADER, caller.user.as_str()),
        (PREFIX_HEADER, prefix),
    ]
    .into_iter()
    .chain(caller.scope.map(|scope| (SCOPE_HEADER, scope)))
    {
        if let Ok(v) = HeaderValue::from_str(v) {
            headers.insert(HeaderName::from_static(k), v);
        }
    }
    headers
}

/// 502 for a surface that did not answer.
fn unreachable_surface(name: &str, e: &reqwest::Error) -> Response {
    tracing::warn!(surface = %name, error = %e, "surface request failed");
    let detail = if e.is_timeout() {
        format!(
            "the {name} surface did not answer within {}s",
            REQUEST_TIMEOUT.as_secs()
        )
    } else {
        format!("the {name} surface could not be reached")
    };
    problem(StatusCode::BAD_GATEWAY, "surface-error", detail)
}

/// The surface's answer to the caller, sandboxed. The credential lives while the answer
/// streams, and is revoked when it ends or the caller goes away.
fn relay(answer: reqwest::Response, delegation: seikika_authz::authn::Delegation) -> Response {
    let mut out = Response::builder().status(answer.status());
    if let Some(h) = out.headers_mut() {
        for (k, v) in answer.headers() {
            if returnable(k) {
                h.append(k.clone(), v.clone());
            }
        }
        // An answer is data, never a page that runs on the portal's origin.
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox; default-src 'none'"),
        );
        h.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
    }
    let stream = answer.bytes_stream().map(move |chunk| {
        let _ = &delegation;
        chunk
    });
    out.body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules have their own test in `confine::files`. Here a server starts the surface.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_shared_server_starts_a_surface_that_cannot_read_its_files() {
        use crate::confine::files::tests::Probe;
        let probe = Probe::new();
        for (config, allowed) in Probe::servers() {
            let state = crate::connectors::tests::reference_state(config);
            let program = probe.program.to_str().unwrap();
            let ended = run_once(&state, "costs", program, &serde_json::json!({}), "").await;
            assert!(ended.unwrap_err().contains("exited before"));
            assert_eq!(probe.could(), allowed);
        }
    }

    /// Programs in other repositories are written for this time, which docs/design/surfaces.md names.
    #[test]
    fn a_surface_has_at_least_15_seconds_to_say_where_it_listens() {
        assert!(READY_TIMEOUT >= Duration::from_secs(15));
    }

    #[test]
    fn a_ready_line_must_name_a_loopback_address_and_this_protocol() {
        assert_eq!(
            ready_address(r#"{"type":"ready","protocol":"v1","listen":"127.0.0.1:7007"}"#),
            Ok("127.0.0.1:7007".parse().unwrap())
        );
        assert!(ready_address(r#"{"type":"ready","protocol":"v1","listen":"[::1]:7007"}"#).is_ok());
        for (line, says) in [
            ("listening on 7007", "not JSON"),
            (r#"{"type":"hello"}"#, "not {\"type\":\"ready\""),
            (
                r#"{"type":"ready","protocol":"v2","listen":"127.0.0.1:1"}"#,
                "protocol",
            ),
            (
                r#"{"type":"ready","protocol":"v1","listen":"0.0.0.0:7007"}"#,
                "not a loopback",
            ),
            (
                r#"{"type":"ready","protocol":"v1","listen":"10.0.0.2:7007"}"#,
                "not a loopback",
            ),
            (
                r#"{"type":"ready","protocol":"v1","listen":"localhost:7007"}"#,
                "not an address",
            ),
            (
                r#"{"type":"ready","protocol":"v1","listen":"127.0.0.1:0"}"#,
                "names no port",
            ),
        ] {
            let e = ready_address(line).unwrap_err();
            assert!(e.contains(says), "{line}: {e}");
        }
    }

    #[test]
    fn no_credential_reaches_a_surface_and_no_cookie_comes_back() {
        for h in [
            "authorization",
            "cookie",
            "x-goog-iap-jwt-assertion",
            "cf-access-jwt-assertion",
            "x-seikika-user",
            "proxy-authorization",
            KEY_HEADER,
            USER_HEADER,
            SCOPE_HEADER,
            PREFIX_HEADER,
        ] {
            assert!(!forwardable(&HeaderName::from_static(h)), "{h}");
        }
        for h in ["accept", "content-type", "if-none-match", "user-agent"] {
            assert!(forwardable(&HeaderName::from_static(h)), "{h}");
        }
        for h in [
            "set-cookie",
            "access-control-allow-origin",
            "access-control-allow-credentials",
            "clear-site-data",
            "location",
            "refresh",
            "strict-transport-security",
            "content-security-policy",
            "x-seikika-user",
            "transfer-encoding",
            "content-length",
        ] {
            assert!(!returnable(&HeaderName::from_static(h)), "{h}");
        }
        for h in [
            "content-type",
            "etag",
            "cache-control",
            "link",
            "x-total-count",
        ] {
            assert!(returnable(&HeaderName::from_static(h)), "{h}");
        }
    }

    #[test]
    fn a_path_is_forwarded_only_under_its_mount_as_written() {
        let addr: SocketAddr = "127.0.0.1:7".parse().unwrap();
        let at = |uri: &str| target(&uri.parse().unwrap(), addr, "/x/echo");
        assert_eq!(at("/x/echo").as_deref(), Some("http://127.0.0.1:7/"));
        assert_eq!(
            at("/x/echo/a/b?c=1").as_deref(),
            Some("http://127.0.0.1:7/a/b?c=1")
        );
        assert_eq!(at("/x/ec%68o/admin"), None);
        assert_eq!(at("/x/echoes/a"), None);
    }

    #[tokio::test]
    async fn a_line_that_never_ends_is_cut_and_the_next_is_read() {
        let mut text = vec![b'a'; MAX_LINE as usize * 3];
        text.extend_from_slice(b"\nnext\r\n");
        let mut r = BufReader::new(&text[..]);
        let first = capped_line(&mut r).await.unwrap().unwrap();
        assert_eq!(first.len(), MAX_LINE as usize);
        assert_eq!(capped_line(&mut r).await.unwrap().as_deref(), Some("next"));
        assert_eq!(capped_line(&mut r).await.unwrap(), None);
    }

    #[test]
    fn a_surface_reaches_core_on_loopback_when_the_server_listens_everywhere() {
        assert_eq!(
            api_url("0.0.0.0:8080".parse().unwrap()),
            "http://127.0.0.1:8080"
        );
        assert_eq!(api_url("[::]:8080".parse().unwrap()), "http://[::1]:8080");
        assert_eq!(
            api_url("127.0.0.1:9".parse().unwrap()),
            "http://127.0.0.1:9"
        );
    }
}
