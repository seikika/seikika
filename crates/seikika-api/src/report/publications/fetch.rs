//! Reading one source over its transport. Each read is bounded in size and time, and runs with
//! only the credentials the source declares.

use super::{Checked, MAX_BYTES, Source, read};
use seikika_model::sources::Transport;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const PROCESS_TIMEOUT: Duration = Duration::from_secs(60);
/// Variables every command source and git call keeps; everything else must be declared.
const BASE_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "LANG",
    "LC_ALL",
    "TZ",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

/// What a read found: the bytes with the HTTP ETag and git commit they came with, or that the
/// served child still has the publication the parent holds.
#[derive(Debug)]
pub(super) enum Fetched {
    NotModified,
    Body(Vec<u8>, Option<String>, Option<String>),
    /// A body already checked against its source's pins, outside the sources' lock.
    Checked(Box<Checked>, Vec<u8>, Option<String>, Option<String>),
}

/// Read a source; a served child also names when the parent's read token expires.
pub(super) async fn fetch(
    source: &Source,
    root: &Path,
    state_dir: &Path,
) -> (Result<Fetched, String>, Option<String>) {
    if source.transport == Some(Transport::Url) {
        return match url(source).await {
            Ok((fetched, expires)) => (Ok(fetched), expires),
            Err(e) => (Err(e), None),
        };
    }
    (read_source(source, root, state_dir).await, None)
}

async fn read_source(source: &Source, root: &Path, state_dir: &Path) -> Result<Fetched, String> {
    let config = &source.config;
    match source.transport {
        Some(Transport::Path) => {
            let path = config.path.as_deref().ok_or("no path")?;
            let (root, path) = (root.to_owned(), PathBuf::from(path));
            let bytes = tokio::task::spawn_blocking(move || read(&root, &path))
                .await
                .map_err(|e| e.to_string())??;
            Ok(Fetched::Body(bytes, None, None))
        }
        Some(Transport::Url) => url(source).await.map(|(fetched, _)| fetched),
        Some(Transport::Git) => git(source, root, state_dir).await,
        Some(Transport::Command) => command(source, root).await,
        None => Err("the source declares no single transport".into()),
    }
}

fn client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(HTTP_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("an HTTP client")
    })
}

/// A served child's report as the token's principal sees it. `partial` asks for what the child
/// has while its own sources are still being read; a conditional request costs a 304 when
/// nothing changed.
async fn url(source: &Source) -> Result<(Fetched, Option<String>), String> {
    let base = source.config.url.as_deref().ok_or("no url")?;
    let endpoint = if base.contains("/v1/views/report") {
        base.to_owned()
    } else {
        format!(
            "{}/v1/views/report?partial=true",
            base.trim_end_matches('/')
        )
    };
    let mut request = client().get(&endpoint);
    if let Some(name) = &source.config.token {
        // `seikika validate` refuses this too; a source is never the way the server's own
        // credentials leave it (threat model F3).
        if seikika_model::sources::never_a_source_token(name) {
            return Err(format!(
                "{name} is one of the server's own credentials and is never sent to a source"
            ));
        }
        let token =
            std::env::var(name).map_err(|_| format!("the token variable {name} is not set"))?;
        request = request.bearer_auth(token);
    }
    if let Some(etag) = source.accepted.as_ref().and_then(|a| a.etag.as_deref()) {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    let mut response = request.send().await.map_err(|e| without_url(&e))?;
    let status = response.status();
    let expires = response
        .headers()
        .get(crate::scope::TOKEN_EXPIRES)
        .and_then(|v| v.to_str().ok())
        // Shown on the parent's entry: an instant, or nothing (threat model F4).
        .filter(|at| seikika_authz::authn::unix_seconds(at).is_some())
        .map(str::to_owned);
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok((Fetched::NotModified, expires));
    }
    let etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    if response.content_length().is_some_and(|n| n > MAX_BYTES) {
        return Err("The report publication exceeds 16 MiB.".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| without_url(&e))? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > MAX_BYTES {
            return Err("The report publication exceeds 16 MiB.".into());
        }
    }
    if !status.is_success() {
        let code = problem_code(&bytes);
        return Err(format!("HTTP {} {code}", status.as_u16())
            .trim_end()
            .to_owned());
    }
    Ok((Fetched::Body(bytes, etag, None), expires))
}

/// The `code` of a child's problem response, if it is a code (`token-expired`): the source's
/// error is the parent's own words about the source, so a child may name a code there but not
/// write prose, and not a long one (threat model F4).
pub(super) fn problem_code(body: &[u8]) -> String {
    let problem: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    problem["code"]
        .as_str()
        .filter(|c| {
            (1..=64).contains(&c.len())
                && c.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        .unwrap_or_default()
        .to_owned()
}

/// reqwest errors name the URL; drop it so a token in a query string never reaches a report.
fn without_url(e: &reqwest::Error) -> String {
    let mut e = e.to_string();
    if let Some(i) = e.find(" for url (") {
        e.truncate(i);
    }
    e
}

/// Run a bounded process with a cleared environment; returns stdout, or stderr's first line.
async fn run(mut command: Command, keep: &[String]) -> Result<Vec<u8>, String> {
    confine(&mut command, keep);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let group = Group(child.id());
    let mut stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    // stderr is drained on its own, so a command that fills it never blocks; stdout stops at
    // the limit and the process is killed there rather than left blocked on a full pipe.
    let mut errors = tokio::spawn(async move {
        let mut err = Vec::new();
        let _ = (&mut stderr).take(64 * 1024).read_to_end(&mut err).await;
        err
    });
    let work = async {
        let mut out = Vec::new();
        let exited = {
            let mut limited = (&mut stdout).take(MAX_BYTES + 1);
            let read = limited.read_to_end(&mut out);
            tokio::pin!(read);
            tokio::select! {
                read = &mut read => {
                    read.map_err(|e| e.to_string())?;
                    None
                }
                status = child.wait() => {
                    let status = status.map_err(|e| e.to_string())?;
                    // Whatever the command left running would keep its output open.
                    group.kill();
                    tokio::time::timeout(Duration::from_secs(1), &mut read)
                        .await
                        .map_err(|_| "its output stayed open after it exited".to_owned())?
                        .map_err(|e| e.to_string())?;
                    Some(status)
                }
            }
        };
        if out.len() as u64 > MAX_BYTES {
            return Err("The report publication exceeds 16 MiB.".to_owned());
        }
        let status = match exited {
            Some(status) => status,
            None => child.wait().await.map_err(|e| e.to_string())?,
        };
        Ok::<_, String>((status, out))
    };
    let outcome = tokio::time::timeout(PROCESS_TIMEOUT, work).await;
    group.kill();
    let (status, out) = match outcome {
        Ok(Ok(result)) => result,
        Ok(Err(e)) => {
            errors.abort();
            return Err(e);
        }
        Err(_) => {
            errors.abort();
            return Err(format!("timed out after {}s", PROCESS_TIMEOUT.as_secs()));
        }
    };
    // A descendant that outlives the command can hold stderr open; don't wait on it for long.
    let err = match tokio::time::timeout(Duration::from_secs(1), &mut errors).await {
        Ok(joined) => joined.unwrap_or_default(),
        Err(_) => {
            errors.abort();
            Vec::new()
        }
    };
    if !status.success() {
        return Err(format!("exited with {status}: {}", failure_line(&err)));
    }
    Ok(out)
}

/// The line of a failed process's stderr that a source's error repeats: the process's own first
/// line, not one a git remote wrote (`remote: …`, `fatal: remote error: …`), without control
/// characters and at most 200 characters long. A source's error is the parent's own words about
/// it, so a child's server may not write them (threat model F4).
pub(super) fn failure_line(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .peekable();
    let said_anything = lines.peek().is_some();
    let line = lines
        .find(|l| !l.starts_with("remote:") && !l.starts_with("fatal: remote error"))
        .unwrap_or(if said_anything {
            "the remote refused the request"
        } else {
            ""
        });
    line.chars().filter(|c| !c.is_control()).take(200).collect()
}

/// Clear the environment but for `BASE_ENV` and `keep`, pipe the output, and give the command
/// its own process group, so whatever it starts is killed with it (`Group`).
fn confine(command: &mut Command, keep: &[String]) {
    command.env_clear();
    for name in BASE_ENV
        .iter()
        .copied()
        .chain(keep.iter().map(String::as_str))
    {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
}

/// A command's process group, killed when the read ends however it ends (done, failed, timed
/// out or cancelled): a source is read, not run, so nothing it started may outlive the read.
struct Group(Option<u32>);

impl Group {
    fn kill(&self) {
        #[cfg(unix)]
        if let Some(pid) = self
            .0
            .and_then(|id| rustix::process::Pid::from_raw(id as i32))
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.kill();
    }
}

/// A custom storage adapter: the command prints the publication on standard output.
async fn command(source: &Source, root: &Path) -> Result<Fetched, String> {
    let argv = &source.config.command;
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]).current_dir(root);
    let bytes = run(command, &source.config.env)
        .await
        .map_err(|e| format!("{}: {e}", argv[0]))?;
    Ok(Fetched::Body(bytes, None, None))
}

async fn git_in(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    command
        .args(seikika_model::git::CONFIG_ARGS)
        .arg("-C")
        .arg(dir)
        .args(args);
    run(command, &[])
        .await
        .map_err(|e| format!("git {}: {e}", args[0]))
}

fn remote(repo: &str) -> bool {
    repo.contains("://") || repo.starts_with("git@")
}

/// The file at a ref of a repository: a local one is read where it is, a remote one through a
/// bare clone kept under the state directory. A new commit must descend from the commit last
/// accepted, so a force-push back to older results is refused rather than shown as current.
async fn git(source: &Source, root: &Path, state_dir: &Path) -> Result<Fetched, String> {
    let config = &source.config;
    let repo = config.git.as_deref().ok_or("no git repository")?;
    let path = config.path.as_deref().ok_or("no path")?;
    let reference = config.git_ref.as_deref().unwrap_or("HEAD");
    let dir = if remote(repo) {
        let dir = state_dir
            .join("sources")
            .join(format!("{}.git", hex(&source.key)));
        if !dir.join("HEAD").exists() {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            git_in(&dir, &["init", "--bare", "--quiet"]).await?;
        }
        git_in(
            &dir,
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--",
                repo,
                &format!("+{reference}:refs/seikika/source"),
            ],
        )
        .await?;
        (dir, "refs/seikika/source".to_owned())
    } else {
        let dir = if Path::new(repo).is_absolute() {
            PathBuf::from(repo)
        } else {
            root.join(repo)
        };
        (dir, reference.to_owned())
    };
    let (dir, reference) = dir;
    let commit = git_in(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .await
    .map_err(|_| format!("{reference} names no commit"))?;
    let commit = String::from_utf8_lossy(&commit).trim().to_owned();
    if let Some(previous) = source.accepted.as_ref().and_then(|a| a.commit.as_deref())
        && previous != commit
        && git_in(&dir, &["merge-base", "--is-ancestor", previous, &commit])
            .await
            .is_err()
    {
        return Err(format!(
            "rewound: commit {commit} does not descend from the accepted {previous}"
        ));
    }
    let object = format!("{commit}:{path}");
    let kind = git_in(&dir, &["cat-file", "-t", &object])
        .await
        .map_err(|_| format!("{path} is not in {commit}"))?;
    if String::from_utf8_lossy(&kind).trim() != "blob" {
        return Err(format!("{path} at {commit} is not a file"));
    }
    let size: u64 = String::from_utf8_lossy(&git_in(&dir, &["cat-file", "-s", &object]).await?)
        .trim()
        .parse()
        .unwrap_or(u64::MAX);
    if size > MAX_BYTES {
        return Err("The report publication exceeds 16 MiB.".into());
    }
    let bytes = git_in(&dir, &["cat-file", "blob", &object]).await?;
    Ok(Fetched::Body(bytes, None, Some(commit)))
}

/// A key as a directory name of fixed length that no other key shares (`a/b` and `a_b` stay
/// apart, and a long key still fits a file name).
pub(super) fn hex(key: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(key.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
