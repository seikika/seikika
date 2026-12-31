//! `seikika serve` and `seikika push`.

use std::{env, num::NonZeroU32, path::Path};

/// Resolve the listen address. An explicit `--listen` or `SEIKIKA_LISTEN` wins. Otherwise
/// `PORT` binds every interface, which is what Cloud Run and `docker run -e PORT` inject.
/// The laptop default stays loopback so a bare `seikika serve` is not exposed.
pub fn listen_addr(explicit: Option<&str>, port: Option<&str>) -> String {
    if let Some(addr) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return addr.to_owned();
    }
    if let Some(port) = port.map(str::trim).filter(|s| !s.is_empty()) {
        return format!("0.0.0.0:{port}");
    }
    "127.0.0.1:8080".to_owned()
}

/// Whether the database URL came from `--database-url` rather than `DATABASE_URL`. Every local
/// user, whatever its UID, can read a process's argv in `/proc/<pid>/cmdline`, and non-dumpable
/// does not hide it; the environment is hidden.
pub fn url_on_command_line(database_url: Option<&str>, env: Option<&str>) -> bool {
    database_url.is_some() && database_url != env
}

/// Whether `listen` (`host:port`) binds only the loopback interface.
pub fn is_loopback(listen: &str) -> bool {
    if let Ok(a) = listen.parse::<std::net::SocketAddr>() {
        return a.ip().is_loopback();
    }
    listen
        .rsplit_once(':')
        .is_some_and(|(host, _)| host.eq_ignore_ascii_case("localhost"))
}

/// The auth mode when `SEIKIKA_AUTH_MODE` is unset: `dev` (the `x-seikika-user` header is
/// trusted) only on loopback, where the caller is on the same machine. Anywhere else a spoofable
/// header would let any client claim any identity, so the default is `token` (PATs only).
pub fn default_auth_mode(listen: &str) -> &'static str {
    if is_loopback(listen) { "dev" } else { "token" }
}

/// Acknowledges `dev` auth off loopback, where any client that reaches the port can claim any
/// identity (D01M885TA0R4HCZTVDSG9F0PHDQ). Without it the server refuses to start.
pub const ALLOW_DEV_OFF_LOOPBACK: &str = "SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK";

/// The auth mode to serve with: `SEIKIKA_AUTH_MODE` when set, else the default for `listen`.
/// Explicit `dev` off loopback also needs [`ALLOW_DEV_OFF_LOOPBACK`].
pub fn auth_mode(
    listen: &str,
    explicit: Option<&str>,
    allow_dev_off_loopback: bool,
) -> Result<String, String> {
    let Some(mode) = explicit.map(str::trim).filter(|m| !m.is_empty()) else {
        return Ok(default_auth_mode(listen).into());
    };
    if mode == "dev" && !is_loopback(listen) && !allow_dev_off_loopback {
        return Err(format!(
            "SEIKIKA_AUTH_MODE=dev on {listen} would let every client that can reach this address claim any identity with x-seikika-user; refusing to start. Use a real mode (`token`, `oidc`, `github`, `iap-google`, `cloudflare-access`), bind loopback, or set {ALLOW_DEV_OFF_LOOPBACK}=1 to accept it"
        ));
    }
    Ok(mode.into())
}

/// How many seconds a stopping server waits for the actions it is carrying out.
pub const SHUTDOWN_GRACE: &str = "SEIKIKA_SHUTDOWN_GRACE_SECONDS";

/// The value of [`SHUTDOWN_GRACE`], 8 seconds by default: container runtimes kill a process 10 to
/// 30 seconds after they ask it to stop, and connector control must have moved by then.
pub fn shutdown_grace(value: Option<&str>) -> Result<std::time::Duration, String> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(std::time::Duration::from_secs(8));
    };
    let seconds = value.parse().ok().filter(|s| *s <= 86_400);
    let seconds = seconds.map(std::time::Duration::from_secs);
    seconds
        .ok_or_else(|| format!("{SHUTDOWN_GRACE} must be a whole number of seconds, 86400 at most"))
}

fn truthy(v: Option<String>) -> bool {
    v.is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes"))
}
use seikika_authz::authn::{
    AuthConfig, Authenticator, Grant, Holder, Limits, Mode, PatLookup, Scope,
};
use seikika_authz::signin::{
    DEFAULT_SESSION_TTL, MemorySessions, Protocol, SessionStore, SignIn, SignInConfig,
};
use seikika_store::{SharedMem, Store};
use std::process::ExitCode;
use std::sync::Arc;

const MIN_SESSION_TTL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
const MAX_SESSION_TTL: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

/// Map a stored token grant to an auth grant. A scope this build doesn't know narrows the token
/// to nothing (`None`) rather than widening it; the expiry is carried through for the
/// authenticator to enforce, and a negative stored expiry clamps to zero (already expired).
fn grant_from(grant: seikika_store::TokenGrant) -> Option<Grant> {
    let scope = match grant.scope.as_deref() {
        None => None,
        Some(s) => Some(Scope::parse(s)?),
    };
    let ids = grant.holder_ids.unwrap_or_default();
    Some(Grant {
        subject: grant.subject,
        limits: Limits {
            scope,
            expires_at: grant.expires_at.map(|at| at.max(0).cast_unsigned()),
        },
        holder: grant.holder_user.map(|user| Holder { user, ids }),
    })
}

struct PgPats(seikika_store::PgStore);

#[async_trait::async_trait]
impl PatLookup for PgPats {
    async fn grant_for(&self, hash: &str) -> Result<Option<Grant>, String> {
        let grant = self.0.token_grant(hash).await.map_err(|e| e.to_string())?;
        Ok(grant.and_then(grant_from))
    }

    async fn without_holder(&self) -> Result<Vec<(String, String)>, String> {
        let tokens = self.0.tokens_without_holder().await;
        tokens.map_err(|e| e.to_string())
    }

    async fn hold(&self, hash: &str, holder: &Holder) -> Result<(), String> {
        let held = self.0.hold_token(hash, &holder.user, &holder.ids).await;
        held.map_err(|e| e.to_string())
    }
}

struct PgSessions(seikika_store::PgStore);

#[async_trait::async_trait]
impl SessionStore for PgSessions {
    async fn create(&self, hash: &str, subject: &str, expires_at: u64) -> Result<(), String> {
        let created = self.0.create_session(hash, subject, expires_at).await;
        created.map_err(|e| e.to_string())
    }

    async fn subject(&self, hash: &str) -> Result<Option<String>, String> {
        let subject = self.0.session_subject(hash).await;
        subject.map_err(|e| e.to_string())
    }

    async fn delete(&self, hash: &str) -> Result<(), String> {
        self.0.delete_session(hash).await.map_err(|e| e.to_string())
    }
}

/// How long a session lasts, from `SEIKIKA_SESSION_TTL`.
fn session_ttl(value: Option<String>) -> Result<std::time::Duration, String> {
    let Some(ttl) = value else {
        return Ok(DEFAULT_SESSION_TTL);
    };
    Ok(seikika_model::manifest::parse_duration(&ttl)
        .filter(|ttl| (MIN_SESSION_TTL..=MAX_SESSION_TTL).contains(ttl))
        .ok_or("SEIKIKA_SESSION_TTL takes 5m to 30d, like 12h")?)
}

/// What browser sign-in is configured with, or `None` when neither `github` mode nor
/// `SEIKIKA_OIDC_CLIENT_ID` asks for it. A setting that would have no effect is an error, so
/// nobody believes sign-in is on, or matches people another way, when it does not.
fn sign_in_config(
    auth: &AuthConfig,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Option<SignInConfig>, String> {
    let get = |key: &str| env(key).filter(|v| !v.trim().is_empty());
    let first_set = |keys: &[&'static str]| keys.iter().copied().find(|key| get(key).is_some());
    let github = ["SEIKIKA_GITHUB_CLIENT_ID", "SEIKIKA_GITHUB_CLIENT_SECRET"];
    if auth.mode == Mode::GitHub {
        let other = [
            "SEIKIKA_OIDC_CLIENT_ID",
            "SEIKIKA_OIDC_CLIENT_SECRET",
            "SEIKIKA_OIDC_SCOPES",
            "SEIKIKA_SUBJECT_CLAIM",
            "SEIKIKA_SUBJECT_EXTERNAL_ID",
            "SEIKIKA_ISSUER",
            "SEIKIKA_AUDIENCE",
            "SEIKIKA_JWKS_URL",
        ];
        if let Some(key) = first_set(&other) {
            return Err(format!("{key} has no effect with SEIKIKA_AUTH_MODE=github"));
        }
        return Ok(Some(SignInConfig::github(
            get(github[0]).unwrap_or_default(),
            get(github[1]),
            get("SEIKIKA_PUBLIC_URL").unwrap_or_default(),
            session_ttl(get("SEIKIKA_SESSION_TTL"))?,
        )));
    }
    if let Some(key) = first_set(&github) {
        return Err(format!("{key} requires SEIKIKA_AUTH_MODE=github"));
    }
    let Some(client_id) = get("SEIKIKA_OIDC_CLIENT_ID") else {
        let unused = [
            "SEIKIKA_OIDC_CLIENT_SECRET",
            "SEIKIKA_OIDC_SCOPES",
            "SEIKIKA_SESSION_TTL",
        ];
        return match first_set(&unused) {
            Some(key) => Err(format!("{key} needs SEIKIKA_OIDC_CLIENT_ID")),
            None => Ok(None),
        };
    };
    if auth.mode != Mode::Oidc {
        return Err("SEIKIKA_OIDC_CLIENT_ID requires SEIKIKA_AUTH_MODE=oidc".into());
    }
    Ok(Some(SignInConfig {
        protocol: Protocol::OpenIdConnect,
        issuer: auth.issuer.clone().unwrap_or_default(),
        client_id,
        client_secret: get("SEIKIKA_OIDC_CLIENT_SECRET"),
        public_url: get("SEIKIKA_PUBLIC_URL").unwrap_or_default(),
        scopes: get("SEIKIKA_OIDC_SCOPES")
            .unwrap_or_else(|| "email profile".into())
            .split_whitespace()
            .filter(|scope| *scope != "openid")
            .map(str::to_owned)
            .collect(),
        subject_claim: auth.subject_claim.clone(),
        subject_external_id: auth.subject_external_id.clone(),
        session_ttl: session_ttl(get("SEIKIKA_SESSION_TTL"))?,
    }))
}

/// The authenticator `serve` uses: the configured mode, tokens and sessions in Postgres when there
/// is one, and browser sign-in when it is configured.
fn authenticator(pg: Option<&seikika_store::PgStore>, mode: Mode) -> Result<Authenticator, String> {
    let auth = AuthConfig::from_env(mode);
    let browser = sign_in_config(&auth, |key| env::var(key).ok())?;
    auth.validate_beside(browser.is_some())?;
    let sign_in = browser
        .map(|config| {
            let sessions: Box<dyn SessionStore> = match pg {
                Some(pg) => Box::new(PgSessions(pg.clone())),
                None => {
                    tracing::warn!("browser sessions are kept in memory: a restart signs everyone out, and replicas do not share them; set DATABASE_URL to keep them");
                    Box::new(MemorySessions::default())
                }
            };
            SignIn::new(config, sessions)
        })
        .transpose()?;
    let pats = pg.map(|pg| Box::new(PgPats(pg.clone())) as Box<dyn PatLookup>);
    Ok(Authenticator::new(auth, pats).with_sign_in(sign_in))
}

/// Set the same transport policy for SQLx and OpenFGA. A query can override the authority host.
fn database_transport(dsn: &str) -> Result<String, String> {
    database_transport_with(dsn, |key| env::var(key).ok())
}

fn database_transport_with(
    dsn: &str,
    env: impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut url = reqwest::Url::parse(dsn).map_err(|_| "invalid Postgres connection URL")?;
    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err("expected a Postgres connection URL".into());
    }
    if url.query_pairs().any(|(k, _)| k == "sslmode") {
        return Ok(dsn.to_owned());
    }
    let requested_mode = url
        .query_pairs()
        .find(|(k, _)| k == "ssl-mode")
        .map(|(_, v)| v.into_owned())
        .or_else(|| env("PGSSLMODE"))
        .filter(|value| !value.is_empty());
    let local = |host: &str| {
        host.starts_with('/')
            || host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    };
    let routing: Vec<_> = url
        .query_pairs()
        .filter(|(k, _)| matches!(k.as_ref(), "host" | "hostaddr"))
        .collect();
    let env_is_local = ["PGHOST", "PGHOSTADDR"]
        .iter()
        .filter_map(|key| env(key))
        .filter(|host| !host.is_empty())
        .all(|host| local(&host))
        && env("PGSERVICE").is_none();
    let local = env_is_local
        && if routing.is_empty() {
            url.host_str().is_some_and(local)
        } else {
            routing.iter().all(|(_, host)| local(host)) && url.host_str().is_none_or(local)
        };
    url.query_pairs_mut().append_pair(
        "sslmode",
        requested_mode
            .as_deref()
            .unwrap_or(if local { "disable" } else { "verify-full" }),
    );
    Ok(url.into())
}

/// [`connect_pg_store`] for a server, which also creates the database it was given.
async fn open_pg_store(url: &str) -> Result<seikika_store::PgStore, String> {
    let created = seikika_store::create_missing_database(&database_transport(url)?).await;
    if let Some(database) = created.map_err(|e| e.to_string())? {
        tracing::warn!(
            database,
            "the server had no such database, so it was created, empty"
        );
    }
    connect_pg_store(url).await
}

async fn connect_pg_store(url: &str) -> Result<seikika_store::PgStore, String> {
    let url = database_transport(url)?;
    let url = url.as_str();
    const MAX_CONNECTIONS: &str = "SEIKIKA_POSTGRES_MAX_CONNECTIONS";
    let cap = match env::var(MAX_CONNECTIONS) {
        Ok(value) => value.parse::<NonZeroU32>().ok(),
        Err(env::VarError::NotPresent) => {
            return seikika_store::PgStore::connect(url)
                .await
                .map_err(|e| e.to_string());
        }
        Err(env::VarError::NotUnicode(_)) => None,
    };
    // Confirmation can hold both a run lease and a publication guard.
    let cap = cap
        .filter(|n| n.get() >= 2)
        .ok_or_else(|| format!("{MAX_CONNECTIONS} must be an integer of at least 2"))?;
    seikika_store::PgStore::connect_with_max_connections(url, cap)
        .await
        .map_err(|e| e.to_string())
}

fn validate_model_policy(
    mode: &Mode,
    has_model: bool,
    allow_unrestricted: bool,
) -> Result<(), String> {
    if *mode != Mode::Dev && !has_model && !allow_unrestricted {
        return Err("shared authentication requires a manifest authorization model; set SEIKIKA_ALLOW_UNRESTRICTED=1 only to grant every authenticated caller administrator access".into());
    }
    Ok(())
}

/// Say when the database accepts too few connections for this instance and the one that replaces it.
async fn warn_of_few_connections(pg: &seikika_store::PgStore, openfga: bool) {
    let fga = if openfga {
        seikika_authz::openfga::max_connections()
    } else {
        0
    };
    let used = pg.connections_used() + fga;
    if let Ok(accepted) = pg.connections_accepted().await
        && accepted < 2 * used
    {
        tracing::warn!(
            accepted,
            used,
            "the database accepts fewer connections than two instances may open; raise its \
             max_connections, or lower SEIKIKA_POSTGRES_MAX_CONNECTIONS or \
             OPENFGA_DATASTORE_MAX_OPEN_CONNS"
        );
    }
}

/// Start OpenFGA for the portal's model: on Postgres with the tuple view, else in memory.
async fn start_authz(
    root: &Path,
    manifest: &seikika_model::Manifest,
    pg: Option<&seikika_store::PgStore>,
    database_url: Option<&str>,
) -> Result<Option<Arc<dyn seikika_authz::Authorizer>>, String> {
    let Some(authz) = &manifest.authz else {
        return Ok(None);
    };
    let dsl = std::fs::read_to_string(root.join(&authz.model))
        .map_err(|e| format!("{}: {e}", authz.model))?;
    let model = seikika_authz::fga_dsl::to_json(&dsl)?;
    if !authz.readers.is_empty() && !seikika_authz::fga_dsl::has_relation(&model, "group", "member")
    {
        return Err(format!(
            "authz.readers names groups, but {} has no `member` relation on `group`, so nobody would be in them",
            authz.model
        ));
    }
    let audited = manifest.audit.iter().any(|audit| !audit.readers.is_empty());
    if audited && !seikika_authz::fga_dsl::has_relation(&model, "group", "member") {
        return Err(format!(
            "audit.readers names groups, but {} has no `member` relation on `group`, so nobody would be in them",
            authz.model
        ));
    }
    let datastore = match database_url {
        Some(url) => {
            let configured = std::env::var("SEIKIKA_OPENFGA_DATASTORE_URI").ok();
            let uri = database_transport(configured.as_deref().unwrap_or(url))?;
            seikika_authz::Datastore::Postgres(uri)
        }
        None => seikika_authz::Datastore::Memory,
    };
    // Store discovery followed by creation is not atomic in OpenFGA. Serialize it
    // with installation of the view, which must name the same store on every replica.
    let (bootstrap, bound_store) = match pg {
        Some(pg) => {
            let mut tx = pg.authz_bootstrap().await.map_err(|e| e.to_string())?;
            let saved = seikika_store::PgStore::authz_store(&mut tx, &manifest.portal.name)
                .await
                .map_err(|e| e.to_string())?;
            let existing = seikika_authz::openfga::tuple_view_store(&mut tx).await?;
            if saved.is_some() && existing.is_some() && saved != existing {
                return Err("OpenFGA store binding disagrees with the installed tuple view".into());
            }
            (Some(tx), saved.or(existing))
        }
        None => (None, None),
    };
    let fga = seikika_authz::OpenFga::start_bound(
        datastore,
        &format!("seikika-{}", manifest.portal.name),
        model,
        bound_store.as_deref(),
    )
    .await?;
    if let Some(mut tx) = bootstrap {
        let store = fga.place()?.store;
        seikika_authz::openfga::install_tuple_view_on(&mut tx, &store).await?;
        seikika_store::PgStore::bind_authz_store(&mut tx, &manifest.portal.name, &store)
            .await
            .map_err(|e| e.to_string())?;
        tx.commit().await.map_err(|e| e.to_string())?;
    }
    Ok(Some(Arc::new(fga)))
}

/// What `start` returns, or `None` when `stop` ends first. That drops the start, which stops OpenFGA
/// and removes the directory with its configuration. It does not stop a migration, because one that
/// is cut off can leave an invalid index.
async fn unless_stopped<T>(
    stop: &mut (impl Future<Output = ()> + Unpin),
    start: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        // In this order, signals are handled before the directory exists.
        biased;
        () = stop => {
            tracing::info!("stopped while starting");
            None
        }
        started = start => Some(started),
    }
}

fn config_from_env(listen: &str) -> Result<seikika_api::Config, String> {
    let mode = auth_mode(
        listen,
        std::env::var("SEIKIKA_AUTH_MODE").ok().as_deref(),
        truthy(std::env::var(ALLOW_DEV_OFF_LOOPBACK).ok()),
    )?;
    if mode == "dev" && !is_loopback(listen) {
        tracing::warn!(
            "SEIKIKA_AUTH_MODE=dev on {listen} ({ALLOW_DEV_OFF_LOOPBACK} is set): every client that can reach this address can claim any identity with x-seikika-user"
        );
    }
    let mut c = seikika_api::Config {
        auth_mode: mode,
        allow_unrestricted: env::var("SEIKIKA_ALLOW_UNRESTRICTED").as_deref() == Ok("1"),
        replaces_policy: env::var("SEIKIKA_REPLACES_POLICY").ok(),
        policy_changes: seikika_api::state::PolicyChanges::from_env()?,
        connector_confinement: seikika_api::confine::Confinement::from_env()?,
        connector_files: seikika_api::confine::files::FileAccess::from_env()?,
        authz_checks: seikika_api::decisions::Checks::from_env()?,
        public_url: env::var("SEIKIKA_PUBLIC_URL")
            .ok()
            .filter(|url| !url.is_empty()),
        notify_internal: seikika_api::notifications::parse_internal(
            &env::var("SEIKIKA_NOTIFY_INTERNAL").unwrap_or_default(),
        )?,
        ..Default::default()
    };
    seikika_api::connectors::init_secrets()?;
    if let Ok(repositories) = env::var("SEIKIKA_PUBLIC_REPOSITORIES") {
        if c.auth_mode != "cloudflare-access" {
            return Err("SEIKIKA_PUBLIC_REPOSITORIES requires cloudflare-access mode".into());
        }
        for repository in repositories.split(',').map(str::trim) {
            let valid = |segment: &str| {
                !segment.is_empty()
                    && !matches!(segment, "." | "..")
                    && segment
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
            };
            let (_, name) = repository
                .split_once('/')
                .filter(|(owner, name)| valid(owner) && valid(name))
                .ok_or(
                    "SEIKIKA_PUBLIC_REPOSITORIES needs comma-separated GitHub owner/repo names",
                )?;
            if c.public_repositories
                .insert(
                    format!("repository:{}", name.to_ascii_lowercase()),
                    repository.into(),
                )
                .is_some()
            {
                return Err("SEIKIKA_PUBLIC_REPOSITORIES needs distinct repository names".into());
            }
        }
    }
    if let Ok(tokens) = std::env::var("SEIKIKA_CONNECTOR_TOKENS") {
        c.connector_tokens = tokens
            .split(',')
            .filter_map(|p| {
                p.split_once('=')
                    .map(|(n, t)| (n.trim().to_owned(), t.trim().to_owned()))
            })
            .collect();
    }
    Ok(c)
}

fn init_serve_telemetry() -> Result<seikika_telemetry::TelemetryGuard, ExitCode> {
    seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: None,
        service_name: None,
        prometheus: Some(true),
        log_format: None,
    })
    .map_err(|e| {
        eprintln!("error: telemetry: {e}");
        ExitCode::from(2)
    })
}

/// Make the server non-dumpable. In-image connectors run as the server's user, and a same-user
/// process may read `/proc/<pid>/environ` (`DATABASE_URL`, `SEIKIKA_SECRET_*`) and `/proc/<pid>/mem`
/// of any dumpable process. A non-dumpable one is readable only by root; it also writes no core
/// dump. Children reset the flag on exec, so connectors and OpenFGA are unaffected.
pub fn harden_process() {
    #[cfg(target_os = "linux")]
    if let Err(e) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        tracing::warn!("cannot make the server non-dumpable: {e}");
    }
}

fn seed_cloudflare_admin(document: &mut serde_json::Value) -> Result<(), String> {
    let login = match env::var("SEIKIKA_SEED_ADMIN") {
        Ok(login) => login,
        Err(env::VarError::NotPresent) => return Ok(()),
        Err(env::VarError::NotUnicode(_)) => return Err("invalid SEIKIKA_SEED_ADMIN".into()),
    };
    if env::var("SEIKIKA_AUTH_MODE").as_deref() != Ok("cloudflare-access")
        || login.is_empty()
        || login.len() > 128
        || !login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    {
        return Err("SEIKIKA_SEED_ADMIN requires a valid login in cloudflare-access mode".into());
    }
    let portal = document
        .pointer("/portal/name")
        .and_then(serde_json::Value::as_str)
        .ok_or("a named portal is required to seed an admin")?;
    let tuple = serde_json::json!({
        "user": format!("user:{login}"),
        "relation": "admin",
        "object": format!("portal:{portal}"),
    });
    document
        .pointer_mut("/authz/tuples")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or("an authorization tuple list is required to seed an admin")?
        .push(serde_json::json!({"static": [tuple]}));
    Ok(())
}

/// A store without Postgres: an adapter process when `--store-command` names one, else memory
/// (seeded from the portal's fixtures with `--fixtures`).
async fn local_store(
    store_command: Option<&str>,
    fixtures: bool,
    root: &Path,
) -> Result<Arc<dyn Store>, String> {
    if let Some(command) = store_command {
        let argv = command.split_whitespace().map(str::to_owned).collect();
        let store = seikika_store::ExecStore::start(argv)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(Arc::new(store));
    }
    let mem = if fixtures {
        seikika_store::load_fixtures(root).map_err(|e| e.to_string())?
    } else {
        seikika_store::MemStore::new()
    };
    Ok(Arc::new(SharedMem(std::sync::Mutex::new(mem))))
}

/// What a served portal shows and answers beside its catalog.
pub fn capabilities() -> Vec<Arc<dyn seikika_api::capability::Capability>> {
    crate::capabilities::all()
}

/// Validate and serve a portal until shutdown.
pub fn serve(
    path: &Path,
    listen: &str,
    database_url: Option<String>,
    store_command: Option<String>,
    fixtures: bool,
) -> ExitCode {
    harden_process();
    let report = match seikika_model::validate_portal(path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if !report.ok() {
        for d in &report.errors {
            eprintln!("ERROR {d}");
        }
        return ExitCode::from(1);
    }
    let mut src = seikika_model::load::load(path).expect("validated above");
    if let Err(error) = seed_cloudflare_admin(&mut src.document) {
        eprintln!("error: authorization: {error}");
        return ExitCode::from(2);
    }
    let manifest = crate::manifest::manifest_from(&src).expect("validated above");
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let database_url_for_fga = database_url.clone();
    let code = rt.block_on(async move {
        // Init after the runtime exists (OTLP batch exporters need it) and before listen.
        let _telemetry = match init_serve_telemetry() {
            Ok(g) => g,
            Err(code) => return code,
        };
        if url_on_command_line(database_url.as_deref(), std::env::var("DATABASE_URL").ok().as_deref()) {
            tracing::warn!(
                "--database-url is readable by every local user in /proc/<pid>/cmdline; set DATABASE_URL instead"
            );
        }
        let (store, pg): (Arc<dyn Store>, _) = match database_url {
            Some(url) => match open_pg_store(&url).await {
                Ok(pg) => (Arc::new(pg.clone()), Some(pg)),
                Err(e) => {
                    eprintln!("error: Postgres: {e}");
                    return ExitCode::from(2);
                }
            },
            None => match local_store(store_command.as_deref(), fixtures, &src.root).await {
                Ok(store) => (store, None),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
        };
        let mode = store.kind();
        let grace = match shutdown_grace(std::env::var(SHUTDOWN_GRACE).ok().as_deref()) {
            Ok(grace) => grace,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        let mut config = match config_from_env(listen) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        config.report_root = Some(src.root.clone());
        config.capabilities = capabilities();
        let auth_mode = match Mode::parse(&config.auth_mode) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        let authn = match validate_model_policy(
            &auth_mode, manifest.authz.is_some(), config.allow_unrestricted,
        ).and_then(|()| authenticator(pg.as_ref(), auth_mode.clone())) {
            Ok(authn) => authn,
            Err(e) => {
                eprintln!("error: authorization configuration: {e}");
                return ExitCode::from(2);
            }
        };
        let openfga_available = std::process::Command::new(seikika_authz::openfga::binary()).arg("version").output().is_ok();
        if let Some(pg) = &pg {
            warn_of_few_connections(pg, manifest.authz.is_some()).await;
        }
        let mut stop = Box::pin(shutdown_signal());
        let authz = if manifest.authz.is_none() {
            None
        } else if openfga_available {
            let start = start_authz(&src.root, &manifest, pg.as_ref(), database_url_for_fga.as_deref());
            match unless_stopped(&mut stop, start).await {
                Some(Ok(a)) => a,
                Some(Err(e)) => {
                    eprintln!("error: authorization: {e}");
                    return ExitCode::from(2);
                }
                None => return ExitCode::SUCCESS,
            }
        } else if auth_mode == Mode::Dev {
            tracing::warn!(
                "no `openfga` binary (`seikika install` fetches it, or set SEIKIKA_OPENFGA_BIN); running WITHOUT authorization (dev mode only)"
            );
            None
        } else {
            eprintln!("error: authorization needs the `openfga` binary; run `seikika install` on the portal to fetch it, or set SEIKIKA_OPENFGA_BIN; refusing to start in {} mode without it (on {listen}; set SEIKIKA_AUTH_MODE=dev{} to serve without authorization)", config.auth_mode, if is_loopback(listen) { String::new() } else { format!(" and {ALLOW_DEV_OFF_LOOPBACK}=1") });
            return ExitCode::from(2);
        };
        let authz_label = if authz.is_some() { "OpenFGA" } else { "none" };
        // Up to 0.19 the policy digest covered the whole document, with the paths and the kinds that
        // Seikika adds. A database that serves this same policy under that digest may go on under
        // the new one.
        let model = authz.as_ref().map(|a| a.model());
        config.earlier_digests = vec![seikika_api::state::policy_hash(&src.as_loaded_by_0_19(), model)];
        let state = seikika_api::app_state_with(manifest, &src.declared(), store, pg, config, authn, authz);
        let listener = match bind(listen).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        // Keep the literal `authorization: …` in the message: m3-acceptance greps server.log for it.
        tracing::info!(
            "seikika: serving {} on http://{listen} ({mode} store, {auth:?} auth, authorization: {authorization}, manifest {manifest})",
            src.manifest_file,
            // The bound address, so `--listen 127.0.0.1:0` names the port it was given.
            listen = listener.local_addr().map_or_else(|_| listen.to_owned(), |a| a.to_string()),
            mode = mode,
            auth = format!("{auth_mode:?}"),
            authorization = authz_label,
            manifest = state.manifest_hash.as_str(),
        );
        serve_until_stopped(state, listener, grace, stop).await
    });
    end(rt);
    code
}

/// How long a server that is done waits for threads that still read a disk or ask a secret store.
const LEFT_OVER: std::time::Duration = std::time::Duration::from_secs(2);

/// End what still runs: the commands of actions that outlasted their time in
/// [`serve_until_stopped`], and the threads of the runtime. Dropping the runtime would wait for
/// those threads for as long as a stalled disk or a silent secret store keeps them.
fn end(rt: tokio::runtime::Runtime) {
    seikika_api::actions::stop_commands();
    let since = std::time::Instant::now();
    rt.shutdown_timeout(LEFT_OVER);
    if since.elapsed() >= LEFT_OVER {
        // The telemetry has ended with the runtime's work.
        eprintln!("seikika: exiting with work still in progress");
    }
}

/// Clients that keep a connection open learn to open another within this time.
const LEAVE: std::time::Duration = std::time::Duration::from_millis(500);
/// Requests get at least this long to be answered, however long the work before them took.
const LAST_ANSWERS: std::time::Duration = std::time::Duration::from_secs(1);

/// Serve requests until the server is told to stop, the work in progress has ended and the requests
/// that arrived are answered, or `grace` has passed. `stop` ends when it is told to, and a second
/// signal stops it at once.
async fn serve_until_stopped(
    state: Arc<seikika_api::AppState>,
    listener: tokio::net::TcpListener,
    grace: std::time::Duration,
    stop: impl Future<Output = ()>,
) -> ExitCode {
    let (stopped, answered) = tokio::sync::oneshot::channel::<()>();
    let stopping = async {
        stop.await;
        tracing::info!("shutting down");
        let deadline = tokio::time::Instant::now() + grace;
        let answer_the_rest = async {
            // Requests are still taken while the work in progress ends.
            tokio::join!(
                seikika_api::control::drain(&state, grace),
                tokio::time::sleep(LEAVE.min(grace))
            );
            let _ = stopped.send(());
            tokio::time::sleep_until(deadline.max(tokio::time::Instant::now() + LAST_ANSWERS))
                .await;
            tracing::warn!("stopping before every request was answered");
        };
        tokio::select! {
            () = answer_the_rest => {}
            () = shutdown_signal() => {}
        }
    };
    let served = seikika_api::serve_until(state.clone(), listener, async {
        let _ = answered.await;
    });
    tokio::select! {
        r = served => {
            if let Err(e) = r {
                eprintln!("error: {e}");
                return ExitCode::from(1);
            }
        }
        () = stopping => {}
    }
    ExitCode::SUCCESS
}

/// Ctrl-C, or SIGTERM on Unix (how containers and scripts stop a server). Exiting afterwards drops
/// the supervised children, so the OpenFGA co-process is killed rather than left running.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Push local fixtures to a running portal and wait for publication.
pub fn push(path: &Path, url: &str) -> ExitCode {
    let root = match seikika_model::load::resolve(path) {
        Ok((root, _)) => root,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let (batches, native) = match seikika_store::read_fixtures(&root) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let client = reqwest::Client::new();
        let mut last = 0u64;
        for (connector, batch) in &batches {
            let body = batch
                .iter()
                .map(|m| m.to_string())
                .collect::<Vec<_>>()
                .join("\n");
            let resp = client
                .post(format!("{url}/v1/ingest"))
                .header("x-seikika-connector", connector)
                .header("content-type", "application/x-ndjson")
                .body(body)
                .send()
                .await;
            match resp {
                Ok(r) if r.status().is_success() => {
                    let v: serde_json::Value = r.json().await.unwrap_or_default();
                    last = v["input_version"].as_u64().unwrap_or(last);
                    println!(
                        "{connector}: {} message(s) → input version {last}",
                        batch.len()
                    );
                }
                Ok(r) => {
                    let status = r.status();
                    eprintln!(
                        "{connector}: {status} {}",
                        r.text().await.unwrap_or_default()
                    );
                    return ExitCode::from(1);
                }
                Err(e) => {
                    eprintln!("{connector}: {e}");
                    return ExitCode::from(2);
                }
            }
        }
        // Native writes need the entity to exist: wait for the snapshot with the records first.
        let snap = client
            .get(format!("{url}/v1/snapshot?min_snapshot={last}"))
            .header("x-seikika-user", "push")
            .send()
            .await;
        if !snap.map(|r| r.status().is_success()).unwrap_or(false) {
            eprintln!("snapshot {last} was not published");
            return ExitCode::from(1);
        }
        for n in &native {
            let r = client
                .put(format!("{url}/v1/entities/{}/native/{}", n.entity, n.field))
                .header(
                    "x-seikika-user",
                    n.author
                        .as_deref()
                        .unwrap_or("user:push")
                        .trim_start_matches("user:"),
                )
                .json(&serde_json::json!({"value": n.value, "reason": n.reason}))
                .send()
                .await;
            match r {
                Ok(r) if r.status().is_success() => {
                    let v: serde_json::Value = r.json().await.unwrap_or_default();
                    last = v["input_version"].as_u64().unwrap_or(last);
                    println!("native {}.{} → input version {last}", n.entity, n.field);
                }
                Ok(r) => {
                    eprintln!(
                        "native {}.{}: {}",
                        n.entity,
                        n.field,
                        r.text().await.unwrap_or_default()
                    );
                    return ExitCode::from(1);
                }
                Err(e) => {
                    eprintln!("native: {e}");
                    return ExitCode::from(2);
                }
            }
        }
        match client
            .get(format!("{url}/v1/snapshot?min_snapshot={last}"))
            .header("x-seikika-user", "push")
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let id = v["snapshot"].as_str().unwrap_or("?");
                if let Some(count) = v["entities"].as_u64() {
                    println!("snapshot {id} published ({count} entities)");
                } else {
                    println!("snapshot {id} published");
                }
                ExitCode::SUCCESS
            }
            _ => {
                eprintln!("snapshot {last} was not published within 10 s");
                ExitCode::from(1)
            }
        }
    })
}

/// The database that holds the tokens. Says what is wrong when there is none.
async fn token_store(database_url: &str) -> Result<seikika_store::PgStore, ExitCode> {
    let refused = |e: String| {
        eprintln!("error: Postgres: {e}");
        ExitCode::from(2)
    };
    let url = database_transport(database_url).map_err(|e| refused(e.to_string()))?;
    seikika_store::PgStore::connect(&url)
        .await
        .map_err(|e| refused(e.to_string()))
}

/// Print the stored tokens, one per line, or one subject's.
pub fn list_tokens(user: Option<&str>, database_url: &str) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let pg = match token_store(database_url).await {
            Ok(pg) => pg,
            Err(code) => return code,
        };
        let tokens = match pg.tokens(user).await {
            Ok(tokens) => tokens,
            Err(e) => return failed(e),
        };
        if tokens.is_empty() {
            eprintln!("no tokens");
            return ExitCode::SUCCESS;
        }
        println!("ID\tUSER\tLABEL\tSCOPE\tCREATED\tEXPIRES\tSTATE\tPERSON");
        for t in tokens {
            let at = seikika_connect::hub::rfc3339;
            let state = match t.expires_at {
                _ if t.revoked => "revoked",
                Some(at) if at <= unix_now() => "expired",
                _ => "active",
            };
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{state}\t{}",
                seikika_authz::authn::token_id(&t.hash),
                t.subject,
                t.label.as_deref().unwrap_or("-"),
                t.scope.as_deref().unwrap_or("-"),
                at(t.created_at),
                t.expires_at.map_or("never".to_owned(), at),
                t.holder.as_deref().unwrap_or("-"),
            );
        }
        ExitCode::SUCCESS
    })
}

/// Revoke the tokens with these ids, or every token of `user`. Nothing is revoked when an id
/// names no token or more than one.
pub fn revoke_tokens(ids: &[String], user: Option<&str>, database_url: &str) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let pg = match token_store(database_url).await {
            Ok(pg) => pg,
            Err(code) => return code,
        };
        let tokens = match pg.tokens(user).await {
            Ok(tokens) => tokens,
            Err(e) => return failed(e),
        };
        let mut chosen: Vec<_> = tokens.iter().collect();
        if user.is_none() {
            chosen.clear();
            for id in ids {
                let mut named = tokens
                    .iter()
                    .filter(|t| id.len() >= 12 && t.hash.starts_with(id.as_str()));
                match (named.next(), named.next()) {
                    (Some(token), None) => chosen.push(token),
                    _ => {
                        eprintln!(
                            "error: {id:?} is not the id of one token; see `seikika token list`"
                        );
                        return ExitCode::from(2);
                    }
                }
            }
        }
        use seikika_store::Revocation;
        let mut revoked = 0;
        for token in chosen {
            match pg.revoke_token(&token.hash).await {
                Ok(done @ (Revocation::Recorded | Revocation::Unrecorded)) => {
                    revoked += 1;
                    println!(
                        "revoked {} of {}",
                        seikika_authz::authn::token_id(&token.hash),
                        token.subject
                    );
                    if done == Revocation::Unrecorded {
                        eprintln!(
                            "warning: the audit log could not be written and does not say so"
                        );
                    }
                }
                Ok(Revocation::NotActive) => println!(
                    "{} was already revoked",
                    seikika_authz::authn::token_id(&token.hash)
                ),
                Err(e) => return failed(e),
            }
        }
        if let (0, Some(user)) = (revoked, user) {
            eprintln!("error: {user} has no token to revoke; see `seikika token list`");
            return ExitCode::from(1);
        }
        ExitCode::SUCCESS
    })
}

/// Listen on `address`, or say why not and what to do about an address in use.
async fn bind(address: &str) -> Result<tokio::net::TcpListener, String> {
    tokio::net::TcpListener::bind(address).await.map_err(|e| {
        let hint = match e.kind() {
            std::io::ErrorKind::AddrInUse => {
                " (another process holds it; pass --listen with a free address or port)"
            }
            _ => "",
        };
        format!("listen {address}: {e}{hint}")
    })
}

fn failed(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(1)
}

/// Decide a new token's expiry from the caller's `--expires-in` and the operator's optional
/// lifetime cap (`SEIKIKA_TOKEN_MAX_TTL`). Returns the absolute expiry in Unix seconds (`None` means
/// the token never expires) and an optional advisory to print. The default — no cap, no
/// `--expires-in` — is unchanged: a non-expiring token, but now with a note pointing at the supported
/// way to limit it. When the operator has set a cap, a new token must carry an expiry within it. Pure
/// so the policy is unit-tested without a database.
fn resolve_token_expiry(
    expires_in: Option<&str>,
    max_ttl: Option<&str>,
    now: u64,
) -> Result<(Option<u64>, Option<String>), String> {
    use seikika_model::manifest::parse_duration;
    let bad = |what: &str| format!("{what} takes a whole number and s, m, h or d, like 90d");
    let requested = match expires_in {
        None => None,
        Some(d) => Some(
            parse_duration(d)
                .filter(|d| !d.is_zero())
                .ok_or_else(|| bad("--expires-in"))?,
        ),
    };
    let cap = match max_ttl {
        None => None,
        Some(c) => Some(
            parse_duration(c)
                .filter(|d| !d.is_zero())
                .ok_or_else(|| bad("SEIKIKA_TOKEN_MAX_TTL"))?,
        ),
    };
    match (cap, requested) {
        (Some(_), None) => Err(format!(
            "this portal requires --expires-in on new tokens, at most {} (SEIKIKA_TOKEN_MAX_TTL)",
            max_ttl.unwrap_or_default()
        )),
        (Some(cap), Some(req)) if req > cap => Err(format!(
            "--expires-in is longer than this portal's limit of {} (SEIKIKA_TOKEN_MAX_TTL)",
            max_ttl.unwrap_or_default()
        )),
        (_, Some(req)) => Ok((Some(now + req.as_secs()), None)),
        (None, None) => Ok((
            None,
            Some(
                "note: this token never expires. Pass --expires-in (for example 90d) to limit it, \
                 or revoke it with `seikika token revoke` when it is no longer needed."
                    .to_owned(),
            ),
        )),
    }
}

/// Create a personal access token, store its hash, and print the token once.
pub fn create_token(
    user: &str,
    label: Option<&str>,
    scope: Option<&str>,
    expires_in: Option<&str>,
    database_url: &str,
) -> ExitCode {
    if let Some(s) = scope
        && Scope::parse(s).is_none()
    {
        eprintln!("error: unknown scope {s:?} ({})", Scope::NAMES);
        return ExitCode::from(2);
    }
    let max_ttl = std::env::var("SEIKIKA_TOKEN_MAX_TTL").ok();
    let expires_at = match resolve_token_expiry(expires_in, max_ttl.as_deref(), unix_now()) {
        Ok((at, note)) => {
            if let Some(note) = note {
                eprintln!("{note}");
            }
            at
        }
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let pg = match token_store(database_url).await {
            Ok(pg) => pg,
            Err(code) => return code,
        };
        let token = match seikika_authz::authn::new_pat() {
            Ok(t) => t,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        let hash = seikika_authz::authn::pat_hash(&token);
        match pg.create_token(&hash, user, label, scope, expires_at).await {
            Ok(()) => {
                println!("{token}");
                let limits = match (scope, expires_at) {
                    (None, None) => String::new(),
                    (s, at) => format!(
                        ", limited to {}{}",
                        s.unwrap_or("everything the user may do"),
                        at.map(|at| format!(" until {}", seikika_connect::hub::rfc3339(at)))
                            .unwrap_or_default()
                    ),
                };
                eprintln!(
                    "personal access token for {user}{limits} (shown once; only its hash is stored)"
                );
                eprintln!(
                    "to revoke it: seikika token revoke {}",
                    seikika_authz::authn::token_id(&hash)
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        }
    })
}

#[cfg(test)]
mod database_tests;
#[cfg(test)]
mod tests {
    use super::{auth_mode, default_auth_mode, listen_addr, shutdown_grace, url_on_command_line};

    mod token_grants {
        use super::super::grant_from;
        use seikika_authz::authn::Scope;
        use seikika_store::TokenGrant;

        fn stored(scope: Option<&str>, expires_at: Option<i64>) -> TokenGrant {
            TokenGrant {
                subject: "user:ada".into(),
                scope: scope.map(str::to_owned),
                expires_at,
                holder_user: None,
                holder_ids: None,
            }
        }

        #[test]
        fn an_unknown_scope_narrows_the_token_to_nothing() {
            // A scope string this build cannot parse must deny, never widen to full access.
            assert!(grant_from(stored(Some("admin"), None)).is_none());
            assert!(grant_from(stored(Some("report:write"), None)).is_none());
        }

        #[test]
        fn a_known_scope_is_carried_through() {
            let grant = grant_from(stored(Some("read"), None)).expect("known scope grants");
            assert_eq!(grant.limits.scope, Some(Scope::Read));
            assert_eq!(grant.subject, "user:ada");
        }

        #[test]
        fn an_expired_token_still_resolves_so_the_authenticator_can_reject_it() {
            // grant_for does not judge expiry; it reports the deadline for the authenticator.
            let past = grant_from(stored(None, Some(1))).expect("a grant with an expiry");
            assert_eq!(past.limits.expires_at, Some(1));
            // A negative stored expiry clamps to zero (already expired), never wraps huge.
            let negative = grant_from(stored(None, Some(-5))).expect("a grant");
            assert_eq!(negative.limits.expires_at, Some(0));
        }
    }

    /// A portal that takes groups of readers from a model of its own.
    pub(super) fn with_model(model: &str) -> (tempfile::TempDir, seikika_model::Manifest) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("model.fga"), model).unwrap();
        let manifest = serde_json::json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:owners", "seikika": env!("CARGO_PKG_VERSION")},
            "authz": {"model": "model.fga", "tuples": [], "readers": [{"groups": ["finance"]}]},
        });
        (dir, serde_json::from_value(manifest).unwrap())
    }

    #[tokio::test]
    async fn groups_of_readers_need_a_model_with_members() {
        let model = "model\n  schema 1.1\ntype user\ntype group\n";
        let (dir, manifest) = with_model(model);
        let started = super::start_authz(dir.path(), &manifest, None, None).await;
        let error = started.err().unwrap();
        assert!(error.contains("no `member` relation"), "{error}");
    }

    #[test]
    fn the_shutdown_grace_is_whole_seconds() {
        let seconds = |v| shutdown_grace(v).map(|d| d.as_secs());
        assert_eq!(seconds(None), Ok(8));
        assert_eq!(seconds(Some("45")), Ok(45));
        assert!(seconds(Some("45s")).is_err());
        assert!(seconds(Some("18446744073709551615")).is_err());
    }

    #[test]
    fn browser_sign_in_is_configured_whole_or_not_at_all() {
        use super::{AuthConfig, Mode, sign_in_config};
        let configured = |mode, vars: &[(&str, &str)]| {
            let mut auth = AuthConfig::from_env(mode);
            auth.issuer = Some("https://id.example".into());
            sign_in_config(&auth, |key| {
                let var = vars.iter().find(|(k, _)| *k == key);
                var.map(|(_, v)| (*v).to_owned())
            })
        };
        assert!(configured(Mode::Oidc, &[]).unwrap().is_none());
        let client = ("SEIKIKA_OIDC_CLIENT_ID", "portal");
        let config = configured(Mode::Oidc, &[client]).unwrap().unwrap();
        assert_eq!(config.scopes, ["email", "profile"]);
        assert_eq!(config.session_ttl.as_secs(), 12 * 3600);
        for (mode, vars) in [
            (Mode::Token, vec![client]),
            (Mode::Dev, vec![client]),
            (Mode::Oidc, vec![("SEIKIKA_OIDC_CLIENT_SECRET", "s")]),
            (Mode::Oidc, vec![("SEIKIKA_SESSION_TTL", "1h")]),
            (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "soon")]),
            (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "1m")]),
            (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "31d")]),
            (Mode::Oidc, vec![client, ("SEIKIKA_GITHUB_CLIENT_ID", "g")]),
            (Mode::Token, vec![("SEIKIKA_GITHUB_CLIENT_SECRET", "s")]),
            (Mode::GitHub, vec![client]),
            (Mode::GitHub, vec![("SEIKIKA_SUBJECT_CLAIM", "login")]),
            (Mode::GitHub, vec![("SEIKIKA_SUBJECT_EXTERNAL_ID", "idp")]),
            (Mode::GitHub, vec![("SEIKIKA_AUDIENCE", "api")]),
            (Mode::GitHub, vec![("SEIKIKA_SESSION_TTL", "1m")]),
        ] {
            assert!(configured(mode, &vars).is_err(), "{vars:?}");
        }
        let app = ("SEIKIKA_GITHUB_CLIENT_ID", "g");
        let secret = ("SEIKIKA_GITHUB_CLIENT_SECRET", "s");
        let url = ("SEIKIKA_PUBLIC_URL", "https://portal.example");
        // GitHub mode is sign-in, so a part left out stops the server.
        for (vars, whole) in [
            (vec![app, secret, url], true),
            (vec![app, secret], false),
            (vec![app, url], false),
            (vec![secret, url], false),
        ] {
            let config = configured(Mode::GitHub, &vars).unwrap().unwrap();
            let made = super::SignIn::new(config, Box::<super::MemorySessions>::default());
            assert_eq!(made.is_ok(), whole, "{vars:?}");
        }
    }

    #[test]
    fn database_clients_verify_remote_certificates_by_default() {
        for (url, mode) in [
            (
                "postgres://db.example/app?application_name=test",
                "verify-full",
            ),
            ("postgres://127.0.0.1/app?host=db.example", "verify-full"),
            ("postgres://127.0.0.1/app", "disable"),
            ("postgres:///app?host=%2Fvar%2Frun%2Fpostgresql", "disable"),
            ("postgres://db.example/app?sslmode=require", "require"),
        ] {
            let dsn = super::database_transport_with(url, |_| None).unwrap();
            let parsed = reqwest::Url::parse(&dsn).unwrap();
            assert_eq!(
                parsed
                    .query_pairs()
                    .find(|(k, _)| k == "sslmode")
                    .unwrap()
                    .1,
                mode
            );
        }
    }

    #[test]
    fn a_local_url_respects_the_database_environment() {
        for (key, value) in [("PGHOSTADDR", "192.0.2.1"), ("PGSSLMODE", "verify-full")] {
            let dsn = super::database_transport_with("postgres://localhost/db", |name| {
                (name == key).then(|| value.into())
            })
            .unwrap();
            assert!(dsn.ends_with("sslmode=verify-full"));
        }
    }

    #[test]
    fn a_database_url_on_the_command_line_is_flagged() {
        let url = Some("postgres://u:p@h/db");
        assert!(url_on_command_line(url, None));
        assert!(url_on_command_line(url, Some("postgres://other")));
        assert!(!url_on_command_line(url, url));
        assert!(!url_on_command_line(None, None));
    }

    #[test]
    fn header_auth_is_the_default_only_on_loopback() {
        for a in [
            "127.0.0.1:8080",
            "[::1]:8080",
            "localhost:8080",
            "127.0.0.2:1",
        ] {
            assert_eq!(default_auth_mode(a), "dev", "{a}");
        }
        for a in [
            "0.0.0.0:8080",
            "[::]:8080",
            "10.0.0.5:8080",
            "example.com:80",
        ] {
            assert_eq!(default_auth_mode(a), "token", "{a}");
        }
    }

    #[test]
    fn port_binds_every_interface_unless_listen_is_set() {
        assert_eq!(listen_addr(None, Some("8080")), "0.0.0.0:8080");
        assert_eq!(listen_addr(None, Some(" 9090 ")), "0.0.0.0:9090");
        assert_eq!(
            listen_addr(Some("127.0.0.1:8080"), Some("9090")),
            "127.0.0.1:8080"
        );
        assert_eq!(listen_addr(None, None), "127.0.0.1:8080");
        assert_eq!(listen_addr(None, Some("")), "127.0.0.1:8080");
        assert_eq!(listen_addr(Some(""), Some("8080")), "0.0.0.0:8080");
    }

    #[test]
    fn explicit_dev_auth_off_loopback_needs_the_acknowledgement() {
        assert_eq!(
            auth_mode("127.0.0.1:8080", Some("dev"), false).as_deref(),
            Ok("dev")
        );
        assert_eq!(
            auth_mode("localhost:8080", Some(" dev "), false).as_deref(),
            Ok("dev")
        );
        let refused = auth_mode("0.0.0.0:8080", Some("dev"), false).unwrap_err();
        assert!(
            refused.contains("SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK=1"),
            "{refused}"
        );
        assert_eq!(
            auth_mode("0.0.0.0:8080", Some("dev"), true).as_deref(),
            Ok("dev")
        );
        assert_eq!(
            auth_mode("0.0.0.0:8080", Some("oidc"), false).as_deref(),
            Ok("oidc")
        );
        assert_eq!(
            auth_mode("0.0.0.0:8080", None, false).as_deref(),
            Ok("token")
        );
        assert_eq!(
            auth_mode("0.0.0.0:8080", Some(""), false).as_deref(),
            Ok("token")
        );
        assert_eq!(
            auth_mode("127.0.0.1:8080", None, false).as_deref(),
            Ok("dev")
        );
    }
}

#[cfg(test)]
mod shared_policy_tests {
    use super::*;
    #[test]
    fn unrestricted_shared_portal_requires_explicit_operator_choice() {
        for mode in [
            Mode::Token,
            Mode::IapGoogle,
            Mode::Oidc,
            Mode::CloudflareAccess,
        ] {
            assert!(validate_model_policy(&mode, false, false).is_err());
            assert!(validate_model_policy(&mode, true, false).is_ok());
            assert!(validate_model_policy(&mode, false, true).is_ok());
        }
        assert!(validate_model_policy(&Mode::Dev, false, false).is_ok());
    }

    #[test]
    fn no_expiry_and_no_cap_keeps_a_forever_token_but_advises() {
        let (at, note) = resolve_token_expiry(None, None, 1_000).unwrap();
        assert_eq!(at, None, "default is unchanged: the token never expires");
        assert!(
            note.unwrap().contains("--expires-in"),
            "but the caller is nudged"
        );
    }

    #[test]
    fn an_explicit_expiry_is_absolute_and_unremarked() {
        let (at, note) = resolve_token_expiry(Some("90d"), None, 1_000).unwrap();
        assert_eq!(at, Some(1_000 + 90 * 24 * 60 * 60));
        assert_eq!(note, None);
    }

    #[test]
    fn a_cap_requires_an_expiry() {
        let err = resolve_token_expiry(None, Some("90d"), 1_000).unwrap_err();
        assert!(err.contains("requires --expires-in"));
        assert!(err.contains("90d"));
    }

    #[test]
    fn a_cap_rejects_a_longer_expiry_and_allows_a_shorter_one() {
        assert!(
            resolve_token_expiry(Some("180d"), Some("90d"), 1_000)
                .unwrap_err()
                .contains("longer than")
        );
        let (at, _) = resolve_token_expiry(Some("30d"), Some("90d"), 1_000).unwrap();
        assert_eq!(at, Some(1_000 + 30 * 24 * 60 * 60));
        // Equal to the cap is allowed.
        assert!(resolve_token_expiry(Some("90d"), Some("90d"), 1_000).is_ok());
    }

    #[test]
    fn a_malformed_duration_is_a_clear_error() {
        assert!(
            resolve_token_expiry(Some("soon"), None, 0)
                .unwrap_err()
                .contains("--expires-in")
        );
        assert!(
            resolve_token_expiry(Some("0d"), None, 0)
                .unwrap_err()
                .contains("--expires-in")
        );
        assert!(
            resolve_token_expiry(None, Some("lots"), 0)
                .unwrap_err()
                .contains("SEIKIKA_TOKEN_MAX_TTL")
        );
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
