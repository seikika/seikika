//! Operators can select existing fetch tools. Commands never come from a dataset.
use super::{Config, INVALID, http};
use std::io::Write;
use std::process::Stdio;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

const ERROR: &str = "dataset adapter failed";
const LIMITED: &str = "API rate limit exceeded. Try again after it resets";
const ARCHIVE_LIMIT: u64 = 128 * 1024 * 1024;

/// A trusted adapter, including optional credentials selected by the operator.
pub(super) enum Adapter {
    Program {
        argv: Vec<String>,
        env: Vec<String>,
    },
    S3 {
        prefix: String,
        endpoint: Option<String>,
    },
    Github {
        resource: String,
        archive: Option<Box<Archive>>,
    },
}

/// Reject empty or malformed environment names before std::env lookup.
pub(super) fn variable(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn repository(name: &str) -> bool {
    let part = |s: &str| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    name.split_once('/')
        .is_some_and(|(owner, repo)| part(owner) && part(repo))
}

fn s3_prefix(prefix: &str) -> bool {
    let Some(path) = prefix.strip_prefix("s3://") else {
        return false;
    };
    path.split('/').all(|key| {
        !matches!(key, "" | "." | "..")
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

impl Adapter {
    /// Validate operator-provided arguments at configuration time.
    pub(super) fn new(config: Config) -> Result<Self, String> {
        match config {
            Config::Command { argv, env }
                if argv.first().is_some_and(|s| !s.trim().is_empty())
                    && argv.iter().all(|s| !s.contains('\0'))
                    && env.iter().all(|s| variable(s)) =>
            {
                Ok(Self::Program { argv, env })
            }
            Config::S3 { prefix, endpoint } if s3_prefix(prefix.trim_end_matches('/')) => {
                if let Some(url) = &endpoint
                    && http::base_url(url)?.scheme() != "https"
                {
                    return Err("the S3 endpoint must use HTTPS".into());
                }
                Ok(Self::S3 {
                    prefix: prefix.trim_end_matches('/').to_owned(),
                    endpoint,
                })
            }
            Config::Github {
                repository: name,
                artifact_id,
            } if repository(&name) && artifact_id != 0 => {
                let resource = format!("repos/{name}/actions/artifacts/{artifact_id}/zip");
                Ok(Self::Github {
                    resource,
                    archive: None,
                })
            }
            _ => Err(INVALID.into()),
        }
    }

    /// Return the exact named object, only after a successful exit.
    pub(super) async fn fetch(&mut self, name: &str, limit: u64) -> Result<Vec<u8>, String> {
        match self {
            Self::Program { argv, env } => {
                let mut cmd = command(&argv[0], env.iter().map(String::as_str));
                cmd.args(&argv[1..]).arg(name);
                run(cmd, limit).await
            }
            Self::S3 { prefix, endpoint } => {
                let mut cmd = command(
                    "aws",
                    [
                        "AWS_ACCESS_KEY_ID",
                        "AWS_SECRET_ACCESS_KEY",
                        "AWS_SESSION_TOKEN",
                        "AWS_REGION",
                        "AWS_DEFAULT_REGION",
                        "AWS_WEB_IDENTITY_TOKEN_FILE",
                        "AWS_ROLE_ARN",
                    ],
                );
                let settings = tempfile::tempdir().map_err(|_| ERROR)?;
                cmd.env("AWS_EC2_METADATA_DISABLED", "true")
                    .env(
                        "AWS_SHARED_CREDENTIALS_FILE",
                        settings.path().join("credentials"),
                    )
                    .env("AWS_CONFIG_FILE", settings.path().join("config"));
                if let Some(url) = endpoint {
                    cmd.arg("--endpoint-url").arg(url);
                }
                cmd.args(["s3", "cp"])
                    .arg(format!("{prefix}/{name}"))
                    .args(["-", "--only-show-errors"]);
                run(cmd, limit).await
            }
            Self::Github { resource, archive } => {
                if archive.is_none() {
                    *archive = Some(Box::new(Archive::open(download(resource).await?)?));
                }
                archive.as_mut().ok_or(ERROR)?.read(name, limit).await
            }
        }
    }
}

fn command<'a>(program: &str, env: impl IntoIterator<Item = &'a str>) -> Command {
    let mut cmd = Command::new(program);
    cmd.env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for key in std::iter::once("PATH").chain(env) {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    #[cfg(unix)]
    cmd.process_group(0);
    cmd
}

#[cfg(unix)]
struct Group(Option<u32>);

#[cfg(unix)]
impl Drop for Group {
    fn drop(&mut self) {
        use rustix::process::{Pid, Signal, kill_process_group};
        if let Some(pid) = self.0.and_then(|id| Pid::from_raw(id as i32)) {
            let _ = kill_process_group(pid, Signal::KILL);
        }
    }
}

async fn run(cmd: Command, limit: u64) -> Result<Vec<u8>, String> {
    match output(cmd, limit).await? {
        (true, bytes) => Ok(bytes),
        (false, _) => Err(ERROR.into()),
    }
}

/// Whether the command succeeded, and what it wrote.
async fn output(mut cmd: Command, limit: u64) -> Result<(bool, Vec<u8>), String> {
    let mut child = cmd.spawn().map_err(|_| "cannot start dataset adapter")?;
    #[cfg(unix)]
    let _group = Group(child.id());
    let mut stream = child.stdout.take().ok_or(ERROR)?.take(limit + 1);
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.map_err(|_| ERROR)?;
    if bytes.len() as u64 > limit {
        return Err("dataset adapter exceeded the read budget".into());
    }
    let status = child.wait().await.map_err(|_| ERROR)?;
    Ok((status.success(), bytes))
}

/// Why GitHub refused a download, from the error body `gh api` writes. Only the status number and
/// text from here are repeated, because the rest of a response can hold anything.
fn refusal(body: &[u8]) -> String {
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(body) else {
        return ERROR.into();
    };
    let message = body["message"].as_str().unwrap_or_default();
    let limited = message.to_ascii_lowercase().contains("rate limit");
    let status = body["status"].as_str().and_then(|s| s.parse::<u16>().ok());
    let (status, cause) = match status {
        None if limited => (String::new(), LIMITED),
        Some(code @ (403 | 429)) if limited => (format!("HTTP {code}, "), LIMITED),
        Some(code @ 400..=599) => (
            format!("HTTP {code}"),
            match code {
                401 => ". Check that the token is valid and has not expired",
                403 => ". Check the token's Actions read access and organization authorization",
                404 => ". Check the repository, artifact ID and token",
                410 => ". The artifact has expired",
                _ => "",
            },
        ),
        _ => return ERROR.into(),
    };
    format!("GitHub refused the artifact download: {status}{cause}")
}

// The Actions API serves a single ZIP. Download at most once per reader,
// even when several components need unrelated cold blobs.
async fn download(resource: &str) -> Result<tempfile::NamedTempFile, String> {
    let mut cmd = command("gh", ["GH_TOKEN", "GITHUB_TOKEN"]);
    let settings = tempfile::tempdir().map_err(|_| ERROR)?;
    cmd.env("GH_CONFIG_DIR", settings.path())
        .env("GH_PROMPT_DISABLED", "1")
        .args(["api", "--hostname", "github.com", resource]);
    let (downloaded, bytes) = output(cmd, ARCHIVE_LIMIT).await?;
    if !downloaded {
        return Err(refusal(&bytes));
    }
    let mut file = tempfile::NamedTempFile::new().map_err(|_| ERROR)?;
    file.write_all(&bytes).map_err(|_| ERROR)?;
    Ok(file)
}

/// Keep one isolated ZIP reader per artifact. Reopening a large index for
/// every missing component would turn a linear read into quadratic work.
pub(super) struct Archive {
    input: tokio::process::ChildStdin,
    output: tokio::process::ChildStdout,
    #[cfg(unix)]
    _group: Group,
    _child: tokio::process::Child,
    _file: tempfile::NamedTempFile,
}

impl Archive {
    fn open(file: tempfile::NamedTempFile) -> Result<Self, String> {
        let mut cmd = command("python3", []);
        cmd.stdin(Stdio::piped())
            .args(["-I", "-S", "-c", MEMBER])
            .arg(file.path());
        let mut child = cmd
            .spawn()
            .map_err(|_| "cannot start dataset archive reader")?;
        Ok(Self {
            input: child.stdin.take().ok_or(ERROR)?,
            output: child.stdout.take().ok_or(ERROR)?,
            #[cfg(unix)]
            _group: Group(child.id()),
            _child: child,
            _file: file,
        })
    }

    // Only validated digest names and the fixed dataset.json can reach
    // the pipe. The reader must validate the entire member before replying.
    async fn read(&mut self, name: &str, limit: u64) -> Result<Vec<u8>, String> {
        let query = format!("{name} {limit}\n");
        self.input
            .write_all(query.as_bytes())
            .await
            .map_err(|_| ERROR)?;
        let size = self.output.read_u64().await.map_err(|_| ERROR)?;
        if size > limit {
            return Err(ERROR.into());
        }
        let mut bytes = vec![0; size as usize];
        self.output
            .read_exact(&mut bytes)
            .await
            .map_err(|_| ERROR)?;
        Ok(bytes)
    }
}

// Use Python's isolated standard library ZIP reader. Never extract paths,
// recurse into members, read outside the budget or accept ambiguous names.
// This profile accepts classic, single-disk ZIPs with no archive comment.
const MEMBER: &str = r#"
import struct, sys, zipfile
path = sys.argv[1]
with open(path, 'rb') as stream:
    stream.seek(-22, 2)
    sig, disk, start, count, total, size, offset, note = struct.unpack('<4s4H2LH', stream.read())
    if sig != b'PK\x05\x06' or disk or start or note or count != total or total > 4096 or size > 1048576:
        sys.exit(2)
    if offset + size + 22 != stream.tell():
        sys.exit(2)
    stream.seek(-42, 2)
    if stream.read(4) == b'PK\x06\x07':
        sys.exit(2)
with zipfile.ZipFile(path) as z:
    members = z.infolist()
    if len(members) != total or len({m.filename for m in members}) != total:
        sys.exit(2)
    for m in members:
        if m.orig_filename != m.filename or '/' in m.filename or chr(92) in m.filename or m.is_dir():
            sys.exit(2)
    for line in sys.stdin.buffer:
        name, cap = line.decode('ascii').split()
        m = z.getinfo(name)
        if m.orig_filename != name or m.file_size > int(cap) or m.compress_type not in (0, 8):
            sys.exit(2)
        if ((m.external_attr >> 16) & 0o170000) not in (0, 0o100000):
            sys.exit(2)
        with z.open(m) as item:
            data = item.read(int(cap) + 1)
        if len(data) != m.file_size:
            sys.exit(2)
        sys.stdout.buffer.write(struct.pack('>Q', len(data)))
        sys.stdout.buffer.write(data)
        sys.stdout.buffer.flush()
"#;
