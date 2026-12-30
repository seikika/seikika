//! OpenFGA inside the Seikika container (D38, Q11 default): the unmodified upstream server run
//! as a supervised co-process on localhost, plus a small HTTP client. With Postgres, OpenFGA's
//! `tuple` table is replaced by a read-only view over `seikika.derived_tuples`, so tuples are
//! never written to OpenFGA (D26). With the memory datastore (tests, `seikika dev`), tuple
//! deltas are written through its API instead.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Stdio;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::process::{Child, Command};

/// An OpenFGA tuple in `(user, relation, object)` order.
pub type Tuple = (String, String, String);

/// The datastore used by the supervised OpenFGA server.
#[derive(Debug, Clone)]
pub enum Datastore {
    Memory,
    /// A Postgres URI OpenFGA can use (its own tables live in the `public` schema).
    Postgres(String),
}

/// How long one request to OpenFGA may take. OpenFGA itself gives up on a check after 3 s.
const REQUEST: Duration = Duration::from_secs(10);
/// How long OpenFGA may take to become healthy.
const HEALTHY: Duration = Duration::from_secs(20);
/// How long to wait before starting OpenFGA again: doubled after each failure, up to the second.
const RESTART: (Duration, Duration) = (Duration::from_millis(100), Duration::from_secs(5));

/// An OpenFGA with one store and one model, started again when its process ends.
pub struct OpenFga {
    http: reqwest::Client,
    /// Where it answers, `None` while it is being started again. Each process gets a port of its
    /// own: whoever takes a dead one's port must not be asked who may read what.
    place: Arc<RwLock<Option<Place>>>,
    pub model: Value,
    pub datastore: Datastore,
    /// With the memory datastore, the tuples written so far, for a process that starts empty.
    written: Arc<Mutex<BTreeSet<Tuple>>>,
    _supervisor: Supervisor,
}

/// One OpenFGA process, and what this portal uses in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub base: String,
    pub store: String,
    pub model_id: String,
    /// The process id, for tests and logs.
    pub pid: Option<u32>,
    key: Key,
}

impl Place {
    /// Whether the process that was asked has not ended. Once it has, another program can answer
    /// in its place.
    #[cfg(unix)]
    fn is_running(&self) -> bool {
        use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
        let Some(pid) = self.pid.and_then(|p| Pid::from_raw(p.cast_signed())) else {
            return false;
        };
        // NOWAIT leaves the end to the supervisor.
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        matches!(waitid(WaitId::Pid(pid), options), Ok(None))
    }

    #[cfg(not(unix))]
    fn is_running(&self) -> bool {
        true
    }
}

/// What one OpenFGA process accepts requests with. Each process gets its own, so the key of one
/// that ended opens nothing.
#[derive(Clone, Default, PartialEq, Eq)]
struct Key(String);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

/// The task that waits for the process. Dropping it kills the process.
struct Supervisor(tokio::task::JoinHandle<()>);

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn client() -> Result<reqwest::Client, String> {
    let client = reqwest::Client::builder().timeout(REQUEST);
    client.build().map_err(|e| e.to_string())
}

fn new_key() -> Result<String, String> {
    crate::authn::new_pat().map_err(|e| format!("no random source: {e}"))
}

/// The keys of one process: the one it is used with, and others that prove it is the one asked.
struct Keys {
    key: String,
    /// Random keys, and whether OpenFGA's configuration has them. In the order of their text, so
    /// the order says nothing.
    proof: BTreeMap<String, bool>,
}

impl Keys {
    /// How many keys of each kind prove it. A program that guesses is right once in 600 million.
    const PROOF: usize = 16;

    fn new() -> Result<Keys, String> {
        let mut proof = BTreeMap::new();
        for i in 0..2 * Self::PROOF {
            proof.insert(new_key()?, i % 2 == 0);
        }
        let key = new_key()?;
        Ok(Keys { key, proof })
    }

    /// The keys OpenFGA is to accept.
    fn accepted(&self) -> Vec<&str> {
        let proof = self.proof.iter().filter(|(_, accepted)| **accepted);
        std::iter::once(self.key.as_str())
            .chain(proof.map(|(key, _)| key.as_str()))
            .collect()
    }

    /// Whether the program at `base` knows which keys are accepted. Only the process that read our
    /// configuration does. `None` when it cannot say yet. The key it is used with is not sent,
    /// since it may be another program.
    async fn proven(&self, http: &reqwest::Client, base: &str) -> Option<bool> {
        for (key, accepted) in &self.proof {
            let asked = http
                .get(format!("{base}/stores?page_size=1"))
                .bearer_auth(key);
            let status = asked.send().await.ok()?.status();
            let as_expected = match accepted {
                true => status.is_success(),
                false => status == reqwest::StatusCode::UNAUTHORIZED,
            };
            if status.is_server_error() {
                return None;
            }
            if !as_expected {
                return Some(false);
            }
        }
        Some(true)
    }
}

/// How often to try other ports when OpenFGA stops while it starts.
const START_ATTEMPTS: usize = 5;

/// Two ports nothing listens on, for HTTP and gRPC. Both are held until both are known, so they
/// differ. Another program can still take one before OpenFGA does.
fn free_ports() -> std::io::Result<(u16, u16)> {
    let free = || std::net::TcpListener::bind("127.0.0.1:0");
    let (http, grpc) = (free()?, free()?);
    Ok((http.local_addr()?.port(), grpc.local_addr()?.port()))
}

/// Why OpenFGA did not start.
enum StartError {
    /// The process stopped, as it does when another program has one of its ports.
    Stopped(std::process::ExitStatus),
    /// Another program answers where it should.
    Another,
    Failed(String),
}

/// Run `openfga run` and wait until it answers, on other ports when it stops while it starts.
/// Returns its address and its process.
async fn run_server(
    http: &reqwest::Client,
    config: &ConfigDir,
    keys: &Keys,
    bin: &str,
    args: &[String],
    mut ports: impl FnMut() -> std::io::Result<(u16, u16)>,
) -> Result<(String, Child), String> {
    let mut why = String::new();
    for _ in 0..START_ATTEMPTS {
        let (http_port, grpc_port) =
            ports().map_err(|e| format!("no free port for OpenFGA: {e}"))?;
        let mut child = config
            .command(bin)
            .map_err(|e| format!("cannot start {bin}: {e}"))?
            .arg("run")
            .args(args)
            .args(["--http-addr", &format!("127.0.0.1:{http_port}")])
            .args(["--grpc-addr", &format!("127.0.0.1:{grpc_port}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("cannot start {bin}: {e}"))?;
        let base = format!("http://127.0.0.1:{http_port}");
        match wait_healthy(http, keys, &base, &mut child, HEALTHY).await {
            Ok(()) => return Ok((base, child)),
            Err(StartError::Stopped(status)) => why = format!(" ({status})"),
            Err(StartError::Another) => why = " (another program answers on its port)".into(),
            Err(StartError::Failed(e)) => return Err(e),
        }
    }
    Err(format!(
        "OpenFGA stopped while it started, {START_ATTEMPTS} times{why}"
    ))
}

/// Wait until `child` answers at `base`. An answer counts only while the process runs, because
/// another program may be the one listening there, and once it has proven itself.
async fn wait_healthy(
    http: &reqwest::Client,
    keys: &Keys,
    base: &str,
    child: &mut Child,
    timeout: Duration,
) -> Result<(), StartError> {
    let deadline = tokio::time::Instant::now() + timeout;
    // A program that took the port may accept the connection and never answer.
    let ask = || {
        http.get(format!("{base}/healthz"))
            .timeout(Duration::from_secs(1))
            .send()
    };
    loop {
        let healthy = matches!(
            ask().await,
            Ok(r) if r.status().is_success()
        );
        let proven = match healthy {
            true => keys.proven(http, base).await,
            false => None,
        };
        match child.try_wait() {
            Ok(None) if proven == Some(true) => return Ok(()),
            Ok(None) if proven == Some(false) => return Err(StartError::Another),
            Ok(None) => {}
            Ok(Some(status)) => return Err(StartError::Stopped(status)),
            Err(e) => return Err(StartError::Failed(format!("cannot watch OpenFGA: {e}"))),
        }
        if tokio::time::Instant::now() > deadline {
            return Err(StartError::Failed("OpenFGA did not become healthy".into()));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Start a process and wait until it answers. The place it returns has no store yet. `ports` chooses
/// the HTTP and gRPC ports of each attempt.
async fn launch(
    http: &reqwest::Client,
    datastore: &Datastore,
    ports: impl FnMut() -> std::io::Result<(u16, u16)>,
) -> Result<(Child, Place), String> {
    let bin = binary();
    let keys = Keys::new()?;
    let config = ConfigDir::new(datastore, &keys.accepted())?;
    let engine = match datastore {
        Datastore::Postgres(_) => "postgres",
        Datastore::Memory => "memory",
    };
    let args = [
        "--datastore-engine",
        engine,
        "--playground-enabled=false",
        "--metrics-enabled=false",
        "--log-level",
        "warn",
    ]
    .map(str::to_owned);
    let (base, child) = run_server(http, &config, &keys, &bin, &args, ports).await?;
    drop(config);
    let pid = child.id();
    let place = Place {
        base,
        pid,
        key: Key(keys.key),
        ..Place::default()
    };
    Ok((child, place))
}

/// Wait for each process to end and start the next one, for as long as the task runs.
async fn supervise(
    http: reqwest::Client,
    datastore: Datastore,
    model: Value,
    written: Arc<Mutex<BTreeSet<Tuple>>>,
    place: Arc<RwLock<Option<Place>>>,
    mut child: Child,
) {
    loop {
        let status = child.wait().await;
        let before = place.write().unwrap().take().unwrap_or_default();
        tracing::error!(?status, "OpenFGA ended; starting it again");
        let mut pause = RESTART.0;
        child = loop {
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(RESTART.1);
            let started = async {
                let (child, mut next) = launch(&http, &datastore, free_ports).await?;
                match &datastore {
                    // The store, its model and the tuples are in Postgres.
                    Datastore::Postgres(_) => {
                        next.store.clone_from(&before.store);
                        next.model_id.clone_from(&before.model_id);
                    }
                    Datastore::Memory => {
                        let tuples: Vec<Tuple> = written.lock().unwrap().iter().cloned().collect();
                        let at = next.clone();
                        let api = Api(&http, &at);
                        next.store = api.create_store("restarted").await?;
                        next.model_id = api.write_model(&next.store, &model).await?;
                        api.write(&next, &tuples, &[]).await?;
                    }
                }
                Ok::<_, String>((child, next))
            };
            match started.await {
                Ok((child, next)) => {
                    *place.write().unwrap() = Some(next);
                    tracing::warn!("OpenFGA answers again");
                    break child;
                }
                Err(error) => tracing::error!(error, "OpenFGA could not be started"),
            }
        };
    }
}

/// Requests to an OpenFGA process.
struct Api<'a>(&'a reqwest::Client, &'a Place);

impl Api<'_> {
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, String> {
        self.answer(method, path, body).await.map_err(|(_, e)| e)
    }

    /// [`Api::call`], with the status of a refusal.
    async fn answer(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, (Option<reqwest::StatusCode>, String)> {
        let Api(http, place) = self;
        let mut req = http
            .request(method, format!("{}{path}", place.base))
            .bearer_auth(&place.key.0);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| (None, format!("OpenFGA {path}: {e}")))?;
        let status = resp.status();
        let v: Value = resp.json().await.unwrap_or(Value::Null);
        if !place.is_running() {
            return Err((None, format!("OpenFGA {path}: it ended meanwhile")));
        }
        if !status.is_success() {
            return Err((Some(status), format!("OpenFGA {path}: {status} {v}")));
        }
        Ok(v)
    }

    async fn create_store(&self, name: &str) -> Result<String, String> {
        let body = json!({"name": name});
        let created = self
            .call(reqwest::Method::POST, "/stores", Some(body))
            .await?;
        let id = created["id"].as_str().map(str::to_owned);
        id.ok_or_else(|| "OpenFGA: store id missing".into())
    }

    async fn write_model(&self, store: &str, model: &Value) -> Result<String, String> {
        let path = format!("/stores/{store}/authorization-models");
        let body = Some(model.clone());
        let written = self.call(reqwest::Method::POST, &path, body).await?;
        let id = written["authorization_model_id"].as_str();
        id.map(str::to_owned)
            .ok_or_else(|| "OpenFGA: model id missing".into())
    }

    /// Remove and add tuples, 100 per request.
    async fn write(&self, place: &Place, added: &[Tuple], removed: &[Tuple]) -> Result<(), String> {
        let path = format!("/stores/{}/write", place.store);
        let key = |(u, r, o): &Tuple| json!({"user": u, "relation": r, "object": o});
        let keys = |chunk: &[Tuple]| chunk.iter().map(key).collect::<Vec<_>>();
        let deletes = removed
            .chunks(100)
            .map(|chunk| json!({"deletes": {"on_missing": "ignore", "tuple_keys": keys(chunk)}}));
        let writes = added
            .chunks(100)
            .map(|chunk| json!({"writes": {"on_duplicate": "ignore", "tuple_keys": keys(chunk)}}));
        for mut body in deletes.chain(writes) {
            body["authorization_model_id"] = json!(place.model_id);
            self.call(reqwest::Method::POST, &path, Some(body)).await?;
        }
        Ok(())
    }

    /// [`Api::write`] without the tuples that OpenFGA refuses by themselves, which it returns with
    /// the reason. It refuses a request as a whole for one name with a space, say.
    async fn write_accepted(
        &self,
        place: &Place,
        added: &[Tuple],
        removed: &[Tuple],
    ) -> Result<Vec<(Tuple, String)>, String> {
        let path = format!("/stores/{}/write", place.store);
        let key = |(u, r, o): &Tuple| json!({"user": u, "relation": r, "object": o});
        let mut refused = Vec::new();
        // The last is written first, and halves of what is refused come back.
        let mut left: Vec<(bool, &[Tuple])> = added.chunks(100).map(|c| (true, c)).collect();
        left.extend(removed.chunks(100).map(|c| (false, c)));
        while let Some((add, chunk)) = left.pop() {
            let keys: Vec<Value> = chunk.iter().map(key).collect();
            let mut body = match add {
                true => json!({"writes": {"on_duplicate": "ignore", "tuple_keys": keys}}),
                false => json!({"deletes": {"on_missing": "ignore", "tuple_keys": keys}}),
            };
            body["authorization_model_id"] = json!(place.model_id);
            match self.answer(reqwest::Method::POST, &path, Some(body)).await {
                Ok(_) => {}
                Err((Some(reqwest::StatusCode::BAD_REQUEST), _)) if chunk.len() > 1 => {
                    let (one, other) = chunk.split_at(chunk.len() / 2);
                    left.extend([(add, one), (add, other)]);
                }
                Err((Some(reqwest::StatusCode::BAD_REQUEST), e)) => {
                    refused.push((chunk[0].clone(), e));
                }
                Err((_, e)) => return Err(e),
            }
        }
        Ok(refused)
    }
}

/// Whether a relation of `model` is "this but not that", so that a missing tuple can grant.
fn excludes(model: &Value) -> bool {
    match model {
        Value::Object(fields) => fields.contains_key("difference") || fields.values().any(excludes),
        Value::Array(items) => items.iter().any(excludes),
        _ => false,
    }
}

/// A store name OpenFGA accepts (3–64 of letters, digits and `-`).
pub fn store_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(64)
        .collect();
    while s.len() < 3 {
        s.push('-');
    }
    s
}

/// The OpenFGA binary: `SEIKIKA_OPENFGA_BIN`, else `openfga` beside Seikika or on PATH, else the
/// one `seikika install` fetched.
pub fn binary() -> String {
    use seikika_model::artifacts::{on_this_machine, openfga_installed};
    if let Ok(configured) = std::env::var("SEIKIKA_OPENFGA_BIN") {
        return configured;
    }
    let name = format!("openfga{}", std::env::consts::EXE_SUFFIX);
    on_this_machine(&name)
        .or_else(|| Some(openfga_installed()).filter(|p| p.is_file()))
        .map_or(name, |p| p.display().to_string())
}

/// How many connections an OpenFGA on Postgres opens at most. Its own default is 30, which for
/// three instances is nearly all that a default Postgres accepts.
const MAX_CONNECTIONS: u32 = 10;

/// The connections that each instance's OpenFGA may open: `OPENFGA_DATASTORE_MAX_OPEN_CONNS` if the
/// operator sets it, which OpenFGA prefers over its configuration file.
pub fn max_connections() -> u32 {
    std::env::var("OPENFGA_DATASTORE_MAX_OPEN_CONNS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(MAX_CONNECTIONS)
}

/// The server's environment variables OpenFGA inherits: its own `OPENFGA_*` settings, Postgres TLS
/// settings and system basics. Not `DATABASE_URL` or `SEIKIKA_*`: in-image connectors run as the
/// same user and can read the environment of any process they share it with.
fn openfga_env() -> impl Iterator<Item = (String, String)> {
    std::env::vars().filter(|(k, _)| {
        ["PATH", "TZ", "SSL_CERT_FILE", "SSL_CERT_DIR"].contains(&k.as_str())
            || (k.starts_with("OPENFGA_")
                && !k.starts_with("OPENFGA_DATASTORE_URI")
                && !k.starts_with("OPENFGA_AUTHN"))
            || k.starts_with("PGSSL")
    })
}

/// A private directory with OpenFGA's `config.yaml`, which it reads from its working directory at
/// start-up. The datastore URI and the preshared key go there rather than into argv, which every
/// local user can read in `/proc/<pid>/cmdline`, or the environment. On Linux the entry only points
/// at OpenFGA's own standard input, which is memory, so they are on no disk. Elsewhere, or where
/// that memory cannot be opened again, it is a file. Removed on drop, once OpenFGA has read it.
struct ConfigDir {
    dir: tempfile::TempDir,
    /// The configuration, unless `config.yaml` holds it.
    memory: Option<std::fs::File>,
}

/// `config` in a file that has no name. OpenFGA opens it more than once, so a pipe would not do.
#[cfg(target_os = "linux")]
fn in_memory(config: &str) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd as _;
    let flags = rustix::fs::MemfdFlags::CLOEXEC;
    let mut memory = std::fs::File::from(rustix::fs::memfd_create("openfga", flags).ok()?);
    std::io::Write::write_all(&mut memory, config.as_bytes()).ok()?;
    // A sandbox may not let a process open its own descriptor again.
    let again = std::fs::read(format!("/proc/self/fd/{}", memory.as_raw_fd()));
    again
        .is_ok_and(|a| a == config.as_bytes())
        .then_some(memory)
}

#[cfg(not(target_os = "linux"))]
fn in_memory(_config: &str) -> Option<std::fs::File> {
    None
}

/// OpenFGA's configuration for `datastore`, which accepts only `keys`.
fn config_yaml(datastore: &Datastore, keys: &[&str]) -> String {
    let quote = |s: &str| serde_json::to_string(s).expect("a string serialises");
    let datastore = match datastore {
        Datastore::Postgres(uri) => format!(
            "datastore:\n  engine: postgres\n  maxOpenConns: {MAX_CONNECTIONS}\n  uri: {}\n",
            quote(uri)
        ),
        Datastore::Memory => "datastore:\n  engine: memory\n".to_owned(),
    };
    let keys: Vec<String> = keys.iter().map(|k| quote(k)).collect();
    let keys = keys.join(", ");
    format!("{datastore}authn:\n  method: preshared\n  preshared:\n    keys: [{keys}]\n")
}

fn config_dir() -> Result<tempfile::TempDir, String> {
    // `tempfile` retries a random name until it creates one, so instances cannot collide.
    let mut builder = tempfile::Builder::new();
    builder.prefix("seikika-openfga-");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    builder
        .tempdir()
        .map_err(|e| format!("cannot create OpenFGA's configuration directory: {e}"))
}

impl ConfigDir {
    fn new(datastore: &Datastore, keys: &[&str]) -> Result<ConfigDir, String> {
        let config = config_yaml(datastore, keys);
        Self::holding(config_dir()?, &config, in_memory(&config))
    }

    fn holding(
        dir: tempfile::TempDir,
        config: &str,
        memory: Option<std::fs::File>,
    ) -> Result<ConfigDir, String> {
        let path = dir.path().join("config.yaml");
        let error = |e: std::io::Error| format!("{}: {e}", path.display());
        #[cfg(target_os = "linux")]
        if memory.is_some() {
            std::os::unix::fs::symlink("/proc/self/fd/0", &path).map_err(error)?;
            return Ok(ConfigDir { dir, memory });
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&path).map_err(error)?;
        std::io::Write::write_all(&mut file, config.as_bytes()).map_err(error)?;
        Ok(ConfigDir { dir, memory })
    }

    fn command(&self, bin: &str) -> std::io::Result<Command> {
        let mut c = Command::new(bin);
        c.current_dir(self.dir.path())
            .env_clear()
            .envs(openfga_env())
            // It keeps a socket in the temporary directory, between its HTTP and its gRPC side.
            // Where it cannot, it uses the gRPC port, which it holds for as long as it runs.
            .env("TMPDIR", "/dev/null");
        if let Some(memory) = &self.memory {
            c.stdin(memory.try_clone()?);
        }
        Ok(c)
    }
}

/// The answers of one batch-check response, in request order. A per-check error (e.g. a datastore
/// timeout) is not a denial: it fails the batch, so the API answers 503 instead of pretending the
/// entity doesn't exist. An absent `allowed` with no error is `false` (proto3 omits default values).
fn batch_results(r: &Value, chunk: &[Tuple]) -> Result<Vec<bool>, String> {
    (0..chunk.len())
        .map(|i| {
            let item = &r["result"][format!("c{i}")];
            match (&item["error"], item["allowed"].as_bool()) {
                (e, _) if !e.is_null() => Err(format!("check {:?} failed: {e}", chunk[i])),
                (_, a) if item.is_object() => Ok(a.unwrap_or(false)),
                _ => Err(format!("check {:?}: no result in the response", chunk[i])),
            }
        })
        .collect()
}

impl OpenFga {
    /// Start OpenFGA, create (or reuse) the store `store_name` and write `model` (JSON).
    pub async fn start(
        datastore: Datastore,
        store_name: &str,
        model: Value,
    ) -> Result<OpenFga, String> {
        Self::start_bound(datastore, store_name, model, None).await
    }

    /// Reuse the catalog's bound store and verify its name before writing a model.
    pub async fn start_bound(
        datastore: Datastore,
        store_name: &str,
        model: Value,
        bound: Option<&str>,
    ) -> Result<OpenFga, String> {
        Self::start_on(datastore, store_name, model, bound, free_ports).await
    }

    /// [`OpenFga::start_bound`] with `ports` choosing the HTTP and gRPC ports of each attempt.
    async fn start_on(
        datastore: Datastore,
        store_name: &str,
        model: Value,
        bound: Option<&str>,
        ports: impl FnMut() -> std::io::Result<(u16, u16)>,
    ) -> Result<OpenFga, String> {
        if let Datastore::Postgres(_) = &datastore {
            let bin = binary();
            let out = ConfigDir::new(&datastore, &[])?
                .command(&bin)
                .map_err(|e| format!("cannot run {bin}: {e}"))?
                .args(["migrate", "--datastore-engine", "postgres"])
                .output()
                .await
                .map_err(|e| format!("cannot run {bin}: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "openfga migrate failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
        }
        let http = client()?;
        // Any local process can reach the loopback port; only the server holds the key.
        let (child, mut first) = launch(&http, &datastore, ports).await?;
        let at = first.clone();
        let api = Api(&http, &at);
        first.store = Self::resolve_store(&api, store_name, bound).await?;
        first.model_id = api.write_model(&first.store, &model).await?;
        let place = Arc::new(RwLock::new(Some(first)));
        let written = Arc::<Mutex<BTreeSet<Tuple>>>::default();
        let supervisor = tokio::spawn(supervise(
            http.clone(),
            datastore.clone(),
            model.clone(),
            written.clone(),
            place.clone(),
            child,
        ));
        Ok(OpenFga {
            http,
            place,
            model,
            datastore,
            written,
            _supervisor: Supervisor(supervisor),
        })
    }

    /// Where OpenFGA answers now. An error while it is being started again.
    pub fn place(&self) -> Result<Place, String> {
        let place = self.place.read().unwrap().clone();
        place.ok_or_else(|| "OpenFGA is being started again".into())
    }

    /// Ask at another place from now on, as tests do.
    pub fn move_to(&self, change: impl FnOnce(&mut Place)) {
        if let Some(place) = self.place.write().unwrap().as_mut() {
            change(place);
        }
    }

    async fn resolve_store(
        api: &Api<'_>,
        store_name: &str,
        bound: Option<&str>,
    ) -> Result<String, String> {
        let name = self::store_name(store_name);
        let Some(id) = bound else {
            return Self::find_or_create_store(api, &name).await;
        };
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err("invalid bound OpenFGA store id".into());
        }
        let store = api
            .call(reqwest::Method::GET, &format!("/stores/{id}"), None)
            .await?;
        if store["id"] != id || store["name"] != name {
            return Err("the existing OpenFGA store is bound to a different portal".into());
        }
        Ok(id.to_owned())
    }

    /// Send a request about the portal's store, whose path starts with `/stores/<id>`. `body` gets
    /// the place it goes to.
    async fn ask(&self, path: &str, body: impl FnOnce(&Place) -> Value) -> Result<Value, String> {
        let place = self.place()?;
        let path = format!("/stores/{}{path}", place.store);
        Api(&self.http, &place)
            .call(reqwest::Method::POST, &path, Some(body(&place)))
            .await
    }

    async fn find_or_create_store(api: &Api<'_>, name: &str) -> Result<String, String> {
        let list = api
            .call(
                reqwest::Method::GET,
                &format!("/stores?page_size=100&name={name}"),
                None,
            )
            .await?;
        if let Some(id) = list["stores"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| s["name"] == name)
            .and_then(|s| s["id"].as_str())
        {
            return Ok(id.to_owned());
        }
        api.create_store(name).await
    }

    /// Switch to a new, empty store (with the same model), e.g. one per test.
    pub async fn fresh_store(&mut self, name: &str) -> Result<(), String> {
        let mut place = self.place()?;
        let at = place.clone();
        let api = Api(&self.http, &at);
        place.store = api.create_store(&store_name(name)).await?;
        place.model_id = api.write_model(&place.store, &self.model).await?;
        self.written.lock().unwrap().clear();
        self.move_to(|now| *now = place);
        Ok(())
    }

    /// Write a model to the current store and return its authorization model ID.
    pub async fn write_model(&self, model: &Value) -> Result<String, String> {
        let place = self.place()?;
        Api(&self.http, &place)
            .write_model(&place.store, model)
            .await
    }

    /// Read all pages, including any chunks that committed before a write failed.
    pub(crate) async fn read_tuples(&self) -> Result<BTreeSet<Tuple>, String> {
        #[derive(serde::Deserialize)]
        struct Page {
            tuples: Vec<Entry>,
            #[serde(default)]
            continuation_token: String,
        }
        #[derive(serde::Deserialize)]
        struct Entry {
            key: Key,
        }
        #[derive(serde::Deserialize)]
        struct Key {
            user: String,
            relation: String,
            object: String,
        }

        let mut tuples = BTreeSet::new();
        let mut token = String::new();
        loop {
            let body = json!({"page_size":100, "continuation_token":token, "consistency":"HIGHER_CONSISTENCY"});
            let result = self.ask("/read", |_| body).await?;
            let page: Page = serde_json::from_value(result)
                .map_err(|e| format!("reading OpenFGA tuples: {e}"))?;
            for entry in page.tuples {
                tuples.insert((entry.key.user, entry.key.relation, entry.key.object));
            }
            if page.continuation_token.is_empty() {
                // Asked after a write that may have stopped halfway.
                if let Datastore::Memory = self.datastore {
                    self.written.lock().unwrap().clone_from(&tuples);
                }
                return Ok(tuples);
            }
            token = page.continuation_token;
        }
    }

    /// Memory datastore only: apply a tuple delta through the write API.
    pub async fn write_tuples(&self, added: &[Tuple], removed: &[Tuple]) -> Result<(), String> {
        let place = self.place()?;
        let api = Api(&self.http, &place);
        api.write(&place, added, removed).await?;
        let mut written = self.written.lock().unwrap();
        for tuple in removed {
            written.remove(tuple);
        }
        written.extend(added.iter().cloned());
        Ok(())
    }

    /// [`OpenFga::write_tuples`], but a tuple that OpenFGA refuses is left out and logged, so that a
    /// mistake in one name does not take every other permission away. Without it nobody is granted
    /// more, unless the model excludes someone by a tuple. Then the write fails.
    pub(crate) async fn publish_tuples(
        &self,
        added: &[Tuple],
        removed: &[Tuple],
    ) -> Result<(), String> {
        let place = self.place()?;
        let api = Api(&self.http, &place);
        let refused = api.write_accepted(&place, added, removed).await?;
        if let Some((_, reason)) = refused.first()
            && excludes(&self.model)
        {
            return Err(reason.clone());
        }
        for ((user, relation, object), reason) in &refused {
            tracing::warn!(%user, %relation, %object, %reason, "left out a permission that OpenFGA cannot hold; correct the name in its source");
        }
        let mut written = self.written.lock().unwrap();
        for tuple in removed {
            written.remove(tuple);
        }
        written.extend(added.iter().cloned());
        for (tuple, _) in &refused {
            written.remove(tuple);
        }
        Ok(())
    }

    /// Check a relation using the current model; a missing `allowed` value denies access.
    pub async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        let key = json!({"user": user, "relation": relation, "object": object});
        let body =
            |place: &Place| json!({"tuple_key": key, "authorization_model_id": place.model_id});
        let r = self.ask("/check", body).await?;
        Ok(r["allowed"].as_bool().unwrap_or(false))
    }

    /// Many checks, 50 per request (OpenFGA's default batch limit).
    pub async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        let mut out = Vec::with_capacity(checks.len());
        for chunk in checks.chunks(50) {
            let items: Vec<Value> = chunk
                .iter()
                .enumerate()
                .map(|(i, (u, r, o))| json!({"tuple_key": {"user": u, "relation": r, "object": o}, "correlation_id": format!("c{i}")}))
                .collect();
            let body =
                |place: &Place| json!({"checks": items, "authorization_model_id": place.model_id});
            let r = self.ask("/batch-check", body).await?;
            out.extend(batch_results(&r, chunk)?);
        }
        Ok(out)
    }

    /// List matching objects of the given type in sorted order using the current model.
    pub async fn list_objects(
        &self,
        user: &str,
        relation: &str,
        object_type: &str,
    ) -> Result<Vec<String>, String> {
        let body = |place: &Place| json!({"type": object_type, "relation": relation, "user": user, "authorization_model_id": place.model_id});
        let r = self.ask("/list-objects", body).await?;
        let mut objs: Vec<String> = r["objects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| o.as_str().map(str::to_owned))
            .collect();
        objs.sort();
        Ok(objs)
    }
}

/// Replace OpenFGA's `tuple` table with a read-only view over `seikika.derived_tuples` for `store`.
/// Idempotent: safe on every start.
///
/// The relation replaced is the `tuple` OpenFGA actually reads: the first base table of that name
/// on this connection's `search_path`, else the view already installed there. A role named
/// `seikika` resolves unqualified names into the `seikika` schema (Postgres puts `$user` ahead of
/// `public`), and that is where `openfga migrate` creates its tables. Replacing only `public.tuple`
/// leaves those checks reading an empty table, so every `can_view` denies.
///
/// Every column must hold what OpenFGA's own writes would. `user_type` in particular follows
/// `tuple.GetUserTypeFromUser` (OpenFGA v1.23.1, `pkg/tuple/tuple.go`): a userset (`type:id#rel`) or
/// a wildcard (`*`, `type:*`) is `userset`, anything else `user`. Some of OpenFGA's reads filter on
/// it and others don't, so a wrong value denies intermittently, whenever the check takes a path that
/// filters (docs/research-log/2026-11-21-openfga-wrong-denials.md).
pub async fn install_tuple_view(pool: &sqlx::PgPool, store: &str) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    install_tuple_view_on(&mut tx, store).await?;
    tx.commit().await.map_err(|e| e.to_string())
}

/// Read the store bound by a previous release's tuple view, including an empty view.
pub async fn tuple_view_store(conn: &mut sqlx::PgConnection) -> Result<Option<String>, String> {
    let schema = tuple_schema(conn).await?;
    let found: Option<Option<String>> = sqlx::query_scalar(
        r#"SELECT substring(pg_get_viewdef(c.oid) FROM $$^\s*SELECT\s+'([[:alnum:]]+)'::text AS store,$$)
           FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
           WHERE n.nspname=$1 AND c.relname='tuple' AND c.relkind='v'"#,
    )
    .bind(schema)
    .fetch_optional(conn)
    .await
    .map_err(|e| format!("reading the bound OpenFGA store: {e}"))?;
    match found {
        Some(None) => Err("cannot identify the OpenFGA store in the existing tuple view".into()),
        Some(binding) => Ok(binding),
        None => Ok(None),
    }
}

/// Install the tuple view using the same transaction that owns portal bootstrap.
pub async fn install_tuple_view_on(
    conn: &mut sqlx::PgConnection,
    store: &str,
) -> Result<(), String> {
    if !store.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!("unexpected OpenFGA store id {store}"));
    }
    if tuple_view_store(conn)
        .await?
        .as_deref()
        .is_some_and(|id| id != store)
    {
        return Err("refusing to rebind the existing OpenFGA tuple view".into());
    }
    let schema = tuple_schema(conn).await?;
    let sql = tuple_view_sql(&schema, store);
    // store was validated as ASCII alphanumeric above; AssertSqlSafe is sqlx 0.9's audited bypass.
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(conn)
        .await
        .map_err(|e| format!("installing the tuple view: {e}"))?;
    Ok(())
}

/// The schema of the `tuple` relation OpenFGA reads on this connection (see
/// [`install_tuple_view`]), validated as a plain identifier.
async fn tuple_schema(conn: &mut sqlx::PgConnection) -> Result<String, String> {
    let found: Option<String> = sqlx::query_scalar(
        r#"SELECT n.nspname::text
           FROM pg_class c
           JOIN pg_namespace n ON n.oid = c.relnamespace
           WHERE c.relname = 'tuple'
             AND c.relkind IN ('r', 'v')
             AND n.nspname = ANY (current_schemas(false))
           ORDER BY CASE c.relkind WHEN 'r' THEN 0 ELSE 1 END,
                    array_position(current_schemas(false), n.nspname)
           LIMIT 1"#,
    )
    .fetch_optional(conn)
    .await
    .map_err(|e| format!("finding OpenFGA's tuple relation: {e}"))?;
    let schema = found.unwrap_or_else(|| "public".to_owned());
    if !schema
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!(
            "unexpected schema for OpenFGA's tuple relation: {schema}"
        ));
    }
    Ok(schema)
}

/// The statements that move OpenFGA's table aside and put the view and its indexes in its place.
fn tuple_view_sql(schema: &str, store: &str) -> String {
    format!(
        r#"
DO $$ BEGIN
  IF EXISTS (
    SELECT 1 FROM pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = '{schema}' AND c.relname = 'tuple' AND c.relkind = 'r'
  ) THEN
    DROP TABLE IF EXISTS {schema}.tuple_openfga_unused;
    ALTER TABLE {schema}.tuple RENAME TO tuple_openfga_unused;
  END IF;
END $$;
CREATE OR REPLACE VIEW {schema}.tuple AS
  SELECT '{store}'::text AS store,
         split_part(object, ':', 1) AS object_type,
         substr(object, strpos(object, ':') + 1) AS object_id,
         relation,
         subject AS _user,
         CASE WHEN subject LIKE '%#%' OR subject = '*' OR subject ~ '^[^:]+:\*$'
              THEN 'userset' ELSE 'user' END AS user_type,
         NULL::text AS condition_name,
         NULL::bytea AS condition_context,
         md5(object || '|' || relation || '|' || subject) AS ulid,
         now() AS inserted_at
  FROM seikika.derived_tuples;
-- OpenFGA filters on the view's computed columns; these let Postgres use an index for them
-- instead of scanning every tuple on every read of a check.
CREATE INDEX IF NOT EXISTS derived_tuples_by_object ON seikika.derived_tuples
  (split_part(object, ':', 1), substr(object, strpos(object, ':') + 1), relation);
CREATE INDEX IF NOT EXISTS derived_tuples_by_user ON seikika.derived_tuples
  (split_part(object, ':', 1), relation, subject);
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_errors_are_not_denials() {
        let t = |o: &str| ("user:alice".to_owned(), "viewer".to_owned(), o.to_owned());
        let chunk = [t("repository:a"), t("repository:b")];
        let ok = json!({"result": {"c0": {"allowed": true}, "c1": {}}});
        assert_eq!(batch_results(&ok, &chunk).unwrap(), vec![true, false]);
        let err =
            json!({"result": {"c0": {"allowed": true}, "c1": {"error": {"message": "timeout"}}}});
        assert!(batch_results(&err, &chunk).unwrap_err().contains("timeout"));
        let missing = json!({"result": {"c0": {"allowed": true}}});
        assert!(batch_results(&missing, &chunk).is_err());
    }

    const URI: &str = r#"postgres://u:p"w@db/x?sslmode=disable"#;

    fn holds_uri_and_key(text: &str) {
        assert!(
            text.contains(r#"uri: "postgres://u:p\"w@db/x?sslmode=disable""#),
            "{text}"
        );
        assert!(text.contains(r#"keys: ["k"]"#), "{text}");
    }

    /// Whoever else opens `config.yaml` gets their own standard input, not the secrets.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_datastore_uri_and_key_are_in_no_file() {
        let dir = ConfigDir::new(&Datastore::Postgres(URI.into()), &["k"]).unwrap();
        let path = dir.dir.path().to_owned();
        let file = path.join("config.yaml");
        // Twice, as OpenFGA does.
        let mut reader = dir.command("sh").unwrap();
        reader.args(["-c", "cat config.yaml && cat config.yaml"]);
        let read = String::from_utf8(reader.output().await.unwrap().stdout).unwrap();
        holds_uri_and_key(&read);
        assert_eq!(read.matches("uri: ").count(), 2, "{read}");
        let mut other = Command::new("cat");
        let other = other.arg(&file).stdin(Stdio::null()).output().await;
        assert_eq!(other.unwrap().stdout, b"");
        for entry in std::fs::read_dir(&path).unwrap() {
            assert!(entry.unwrap().file_type().unwrap().is_symlink());
        }
        drop(dir);
        assert!(!path.exists());
    }

    #[test]
    fn without_such_memory_they_are_in_a_private_file_until_dropped() {
        let config = config_yaml(&Datastore::Postgres(URI.into()), &["k"]);
        let dir = ConfigDir::holding(config_dir().unwrap(), &config, None).unwrap();
        let path = dir.dir.path().to_owned();
        let file = path.join("config.yaml");
        holds_uri_and_key(&std::fs::read_to_string(&file).unwrap());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode();
            assert_eq!(mode(&path) & 0o777, 0o700);
            assert_eq!(mode(&file) & 0o777, 0o600);
        }
        drop(dir);
        assert!(!path.exists());
    }

    #[test]
    fn many_live_instances_each_get_their_own_directory() {
        // Names built from a released port repeat well before this many (#640).
        let dirs: Vec<ConfigDir> = (0..1000)
            .map(|_| ConfigDir::new(&Datastore::Memory, &["k"]).unwrap())
            .collect();
        drop(dirs);
    }

    /// A small model, or nothing where there is no OpenFGA to run it.
    fn model_to_run() -> Option<Value> {
        if std::process::Command::new(binary())
            .arg("version")
            .output()
            .is_err()
        {
            assert!(
                std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
                "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
            );
            eprintln!("skipping: openfga binary not found (set SEIKIKA_OPENFGA_BIN)");
            return None;
        }
        let dsl =
            "model\n  schema 1.1\ntype user\ntype doc\n  relations\n    define viewer: [user]\n";
        Some(crate::fga_dsl::to_json(dsl).unwrap())
    }

    #[tokio::test]
    async fn a_port_taken_meanwhile_costs_one_more_attempt() {
        let Some(model) = model_to_run() else { return };
        for http_is_taken in [true, false] {
            let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let taken = other.local_addr().unwrap().port();
            let mut attempts = 0;
            let ports = || {
                attempts += 1;
                let (http, grpc) = free_ports()?;
                Ok(match (attempts, http_is_taken) {
                    (1, true) => (taken, grpc),
                    (1, false) => (http, taken),
                    _ => (http, grpc),
                })
            };
            let started =
                OpenFga::start_on(Datastore::Memory, "ports", model.clone(), None, ports).await;
            assert!(started.is_ok(), "{:?}", started.err());
            assert_eq!(attempts, 2, "HTTP port taken: {http_is_taken}");
        }
    }

    /// A program that took the port and says yes to everything, before OpenFGA could find out.
    #[cfg(unix)]
    #[tokio::test]
    async fn another_program_on_the_port_is_not_asked() {
        let keys = Keys::new().unwrap();
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", other.local_addr().unwrap());
        let heard = Arc::<Mutex<String>>::default();
        let log = heard.clone();
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
            while let Ok((mut socket, _)) = other.accept().await {
                let mut request = vec![0; 4096];
                let n = socket.read(&mut request).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]);
                log.lock().unwrap().push_str(&request);
                let yes = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
                let _ = socket.write_all(yes.as_bytes()).await;
            }
        });
        let mut starting = Command::new("sleep")
            .arg("60")
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let http = client().unwrap();
        let started = wait_healthy(&http, &keys, &base, &mut starting, HEALTHY).await;
        assert!(matches!(started, Err(StartError::Another)));
        let heard = heard.lock().unwrap();
        assert!(heard.contains("/stores"), "it was asked for proof");
        assert!(!heard.contains(&keys.key), "it was sent the key");
    }

    #[tokio::test]
    async fn a_server_that_keeps_stopping_is_reported() {
        let Some(model) = model_to_run() else { return };
        let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = other.local_addr().unwrap().port();
        let ports = || Ok((free_ports()?.0, taken));
        let started = OpenFga::start_on(Datastore::Memory, "ports", model, None, ports).await;
        let error = started.err().unwrap();
        assert!(error.contains("stopped while it started"), "{error}");
    }

    /// An OpenFGA in memory with that model.
    #[cfg(target_os = "linux")]
    async fn docs(name: &str) -> Option<OpenFga> {
        let fga = OpenFga::start(Datastore::Memory, name, model_to_run()?).await;
        Some(fga.unwrap())
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_killed_openfga_is_started_again_with_the_same_answers() {
        let Some(fga) = docs("killed").await else {
            return;
        };
        let doc = |user: &str| (user.to_owned(), "viewer".to_owned(), "doc:1".to_owned());
        fga.write_tuples(&[doc("user:ann"), doc("user:bob")], &[])
            .await
            .unwrap();
        fga.write_tuples(&[], &[doc("user:bob")]).await.unwrap();
        let before = fga.place().unwrap();
        let pid = before.pid.unwrap().to_string();
        let killed = std::process::Command::new("kill")
            .args(["-9", &pid])
            .status();
        assert!(killed.unwrap().success());
        let after = tokio::time::timeout(HEALTHY, async {
            loop {
                match fga.place() {
                    Ok(place) if place != before => return place,
                    _ => tokio::time::sleep(Duration::from_millis(20)).await,
                }
            }
        })
        .await
        .expect("OpenFGA is started again");
        assert_ne!(after.pid, before.pid);
        assert_ne!(after.key, before.key, "the old key opens nothing");
        assert!(after.is_running() && !before.is_running());
        let checks = [doc("user:ann"), doc("user:bob")];
        assert_eq!(fga.batch_check(&checks).await.unwrap(), [true, false]);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn openfga_gets_no_server_credentials() {
        let Some(fga) = docs("env-test").await else {
            return;
        };
        let place = fga.place().unwrap();
        let pid = place.pid.unwrap();
        let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap();
        let mut allowed: BTreeSet<String> = openfga_env().map(|(k, _)| k).collect();
        allowed.insert("TMPDIR".into());
        for var in environ.split(|b| *b == 0).filter(|v| !v.is_empty()) {
            let key = String::from_utf8_lossy(var.split(|b| *b == b'=').next().unwrap());
            assert!(allowed.contains(key.as_ref()), "OpenFGA inherited {key}");
        }
        let cmdline =
            String::from_utf8_lossy(&std::fs::read(format!("/proc/{pid}/cmdline")).unwrap())
                .into_owned();
        assert!(!cmdline.contains("datastore-uri"), "{cmdline}");
        let anonymous = reqwest::Client::new()
            .get(format!("{}/stores", place.base))
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), 401, "OpenFGA answers only the server");
        let sockets = std::fs::read_to_string("/proc/net/unix").unwrap();
        assert!(!sockets.contains(&format!("openfga-{pid}-")), "{sockets}");
        let cwd = std::fs::read_link(format!("/proc/{pid}/cwd")).unwrap();
        assert!(!cwd.join("config.yaml").exists(), "{}", cwd.display());
    }
}
