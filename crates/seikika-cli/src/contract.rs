//! `seikika contract`: schema contracts for databases that several clients share
//! (docs/design/schema-contracts.md). `check` runs offline, in CI against the merge base;
//! `migrate`, `verify` and `guard` work against Postgres.
//!
//! Exit codes: 0 when the contract holds, 1 when it refuses (an incompatible change, drift, a store
//! that does not admit this client), 2 when it could not tell (bad input, an unreachable database).

use clap::{Subcommand, ValueEnum};
use seikika_store::schema_contract::{Contract, Role, pg};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The `seikika contract` subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Check a contract file: migration ids, levels, files and declared relations. With
    /// `--against REV`, also check that it is a compatible change from the file at that git
    /// revision: applied migrations unchanged, and every breaking change named by a raised level.
    Check {
        /// The contract file (YAML).
        file: PathBuf,
        /// A git revision to compare with, such as the merge base of a pull request.
        #[arg(long)]
        against: Option<String>,
    },
    /// Apply the contract's missing migrations to a Postgres database, with their ledger rows, in
    /// one transaction under the contract's lock; then verify it as a writer.
    Migrate {
        file: PathBuf,
        /// The environment variable holding the database URL. A URL holds a password, so it is
        /// never an argument.
        #[arg(long, default_value = "DATABASE_URL")]
        database_url_env: String,
    },
    /// Check that a client at this contract's level may write or read the database: the ledger
    /// matches the file, admits the level, and every declared relation has its columns and types.
    Verify {
        file: PathBuf,
        #[arg(long = "as", value_enum, default_value = "writer")]
        role: RoleArg,
        #[arg(long, default_value = "DATABASE_URL")]
        database_url_env: String,
    },
    /// Print SQL that a client runs first in its own transaction: it holds the contract's lock
    /// shared and fails with `seikika-contract: …` unless the ledger admits this level.
    Guard {
        file: PathBuf,
        #[arg(long = "as", value_enum, default_value = "writer")]
        role: RoleArg,
    },
}

/// `--as`: whether the client writes or reads.
#[derive(Clone, Copy, ValueEnum)]
pub enum RoleArg {
    Writer,
    Reader,
}

impl From<RoleArg> for Role {
    fn from(r: RoleArg) -> Self {
        match r {
            RoleArg::Writer => Role::Writer,
            RoleArg::Reader => Role::Reader,
        }
    }
}

fn refuse(lines: impl IntoIterator<Item = String>) -> ExitCode {
    for line in lines {
        eprintln!("REFUSED {line}");
    }
    ExitCode::from(1)
}

fn failed(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::from(2)
}

fn dir(file: &Path) -> PathBuf {
    file.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_owned()
}

/// Load a contract from the working tree. Problems in the file itself refuse (exit 1).
fn load(file: &Path) -> Result<Contract, ExitCode> {
    let text =
        std::fs::read_to_string(file).map_err(|e| failed(format!("{}: {e}", file.display())))?;
    let base = dir(file);
    Contract::load(&text, |p| {
        std::fs::read(base.join(p)).map_err(|e| format!("{p}: {e}"))
    })
    .map_err(|problems| refuse(problems.iter().map(|p| format!("{}: {p}", file.display()))))
}

fn git_show(base: &Path, rev: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(base)
        .args(["cat-file", "blob", &format!("{rev}:./{path}")])
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        return Ok(Some(out.stdout));
    }
    // Tell a path that is absent at the revision from a revision that does not exist.
    let exists = std::process::Command::new("git")
        .arg("-C")
        .arg(base)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if exists.status.success() {
        Ok(None)
    } else {
        Err(format!("{rev} is not a git revision here"))
    }
}

fn check(file: &Path, against: Option<&str>) -> ExitCode {
    let contract = match load(file) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let Some(rev) = against else {
        println!(
            "ok {}: contract {} at level {}, {} relations",
            file.display(),
            contract.name,
            contract.level(),
            contract.relations.len()
        );
        return ExitCode::SUCCESS;
    };
    let base = dir(file);
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let old_text = match git_show(&base, rev, name) {
        Ok(Some(bytes)) => match String::from_utf8(bytes) {
            Ok(t) => t,
            Err(_) => return failed(format!("{} at {rev} is not UTF-8", file.display())),
        },
        Ok(None) => {
            println!(
                "ok {}: a new contract ({} at level {}), absent at {rev}",
                file.display(),
                contract.name,
                contract.level()
            );
            return ExitCode::SUCCESS;
        }
        Err(e) => return failed(e),
    };
    let old = match Contract::load(&old_text, |p| {
        git_show(&base, rev, p)?.ok_or_else(|| format!("{p} is absent at {rev}"))
    }) {
        Ok(c) => c,
        Err(problems) => {
            return failed(format!(
                "{} at {rev} does not load: {}",
                file.display(),
                problems
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
    };
    let problems = contract.compatible_with(&old);
    if !problems.is_empty() {
        return refuse(
            problems
                .iter()
                .map(|p| format!("{} against {rev}: {p}", file.display())),
        );
    }
    println!(
        "ok {}: compatible with {rev} (level {} -> {})",
        file.display(),
        old.level(),
        contract.level()
    );
    ExitCode::SUCCESS
}

fn url(var: &str) -> Result<String, ExitCode> {
    std::env::var(var)
        .ok()
        .filter(|u| !u.is_empty())
        .ok_or_else(|| failed(format!("set {var} to the database URL")))
}

fn database(file: &Path, var: &str, role: Role, migrate: bool) -> ExitCode {
    let contract = match load(file) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let url = match url(var) {
        Ok(u) => u,
        Err(code) => return code,
    };
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => return failed(e),
    };
    let by = format!("seikika {}", env!("CARGO_PKG_VERSION"));
    let result = rt.block_on(async {
        let migrated = if migrate {
            Some(pg::migrate(&url, &contract, &by).await?)
        } else {
            None
        };
        let store = pg::verify(&url, &contract, role).await?;
        Ok::<_, pg::Error>((migrated, store))
    });
    match result {
        Ok((migrated, store)) => {
            if let Some(m) = migrated {
                let applied = if m.applied.is_empty() {
                    "nothing to apply".to_owned()
                } else {
                    format!(
                        "applied {}",
                        m.applied
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                println!("migrated {}: {applied}", contract.name);
            }
            println!(
                "ok {} as {} at level {}: the store is at level {store}",
                contract.name,
                role.name(),
                contract.level()
            );
            ExitCode::SUCCESS
        }
        Err(pg::Error::Refused(p)) => refuse([format!("{}: {p}", contract.name)]),
        Err(pg::Error::Failed(e)) => failed(redact(&e, &url)),
    }
}

/// Percent-decode a URL component; a malformed escape stays as it is.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (
            b[i],
            b.get(i + 1).and_then(|c| hex(*c)),
            b.get(i + 2).and_then(|c| hex(*c)),
        ) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The user names and passwords a connection string carries: in its authority, and as libpq's
/// `user` and `password` query parameters; each as written and percent-decoded.
fn credentials(url: &str) -> (Vec<String>, Vec<String>) {
    let (mut users, mut passwords) = (Vec::new(), Vec::new());
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (before_query, query) = rest.split_once('?').unwrap_or((rest, ""));
    let authority = before_query.split('/').next().unwrap_or("");
    if let Some((info, _)) = authority.rsplit_once('@') {
        let (u, p) = info.split_once(':').unwrap_or((info, ""));
        users.push(u.to_owned());
        passwords.push(p.to_owned());
    }
    for pair in query.split('&') {
        match pair.split_once('=') {
            Some(("user", v)) => users.push(v.to_owned()),
            Some(("password", v)) => passwords.push(v.to_owned()),
            _ => {}
        }
    }
    let both = |v: Vec<String>| {
        let mut all: Vec<String> = v.iter().flat_map(|s| [s.clone(), decode(s)]).collect();
        all.retain(|s| !s.is_empty());
        // Longest first, so a secret that contains another is replaced whole.
        all.sort_by_key(|s| std::cmp::Reverse(s.len()));
        all.dedup();
        all
    };
    (both(users), both(passwords))
}

/// Replace `word` where it stands as a whole word, so a short user name such as `dx` does not
/// mask `index`.
fn replace_word(text: &str, word: &str) -> String {
    let inside = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let bounded =
            !inside(out.chars().next_back()) && !inside(tail[word.len()..].chars().next());
        out.push_str(if bounded { "***" } else { word });
        rest = &tail[word.len()..];
    }
    out.push_str(rest);
    out
}

/// Keep the connection string's passwords and user names out of an error message: a password
/// wherever it appears, a user name where it stands as a word.
fn redact(message: &str, url: &str) -> String {
    let (users, passwords) = credentials(url);
    let mut out = message.to_owned();
    for p in &passwords {
        out = out.replace(p.as_str(), "***");
    }
    for u in &users {
        out = replace_word(&out, u);
    }
    out
}

/// Run one `seikika contract` subcommand and return its exit code.
pub fn run(command: Command) -> ExitCode {
    match command {
        Command::Check { file, against } => check(&file, against.as_deref()),
        Command::Migrate {
            file,
            database_url_env,
        } => database(&file, &database_url_env, Role::Writer, true),
        Command::Verify {
            file,
            role,
            database_url_env,
        } => database(&file, &database_url_env, role.into(), false),
        Command::Guard { file, role } => match load(&file) {
            Ok(c) => {
                print!("{}", pg::guard(&c, role.into()));
                ExitCode::SUCCESS
            }
            Err(code) => code,
        },
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn redacts_the_user_and_password() {
        let url = "postgres://dx:s3cr3t@db.example/x";
        assert_eq!(
            super::redact(
                "password authentication failed for user \"dx\" with s3cr3t",
                url
            ),
            "password authentication failed for user \"***\" with ***"
        );
        assert_eq!(
            super::redact("no password", "postgres://db/x"),
            "no password"
        );
    }

    #[test]
    fn redacts_decoded_names_and_query_credentials_but_not_parts_of_words() {
        let url = "postgres://us%40er:p%2Fw@db/x?user=other&password=hunter22";
        assert_eq!(
            super::redact("role \"us@er\" p/w us%40er p%2Fw", url),
            "role \"***\" *** *** ***"
        );
        assert_eq!(
            super::redact("user \"other\" said hunter22", url),
            "user \"***\" said ***"
        );
        // A short user name is replaced only where it stands alone.
        assert_eq!(
            super::redact("role \"dx\" has no index", "postgres://dx:pw@db/x"),
            "role \"***\" has no index"
        );
    }
}
