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
    #[cfg(feature = "server")]
    Migrate {
        file: PathBuf,
        /// The environment variable holding the database URL. A URL holds a password, so it is
        /// never an argument.
        #[arg(long, default_value = "DATABASE_URL")]
        database_url_env: String,
    },
    /// Check that a client at this contract's level may write or read the database: the ledger
    /// matches the file, admits the level, and every declared relation has its columns and types.
    #[cfg(feature = "server")]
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

/// Run git in `dir` and return its standard output, or `None` when it exits non-zero.
fn git(dir: &Path, args: &[&str]) -> Result<Option<Vec<u8>>, String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    Ok(out.status.success().then_some(out.stdout))
}

/// The contract file at `rev` that `file` is a version of: the same path, or, when the file was
/// moved, the one file at `rev` that declares the same contract name. `None` when the contract is
/// new at `rev`; the path it was found at otherwise, relative to the repository's root when moved.
fn base_contract(file: &Path, rev: &str, name: &str) -> Result<Option<(String, Contract)>, String> {
    let base = dir(file);
    let leaf = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if let Some(bytes) = git_show(&base, rev, leaf)? {
        let at = format!("{} at {rev}", file.display());
        return load_at(&base, rev, "", &bytes, &at).map(|c| Some((file.display().to_string(), c)));
    }
    // Moved or renamed: a contract is named by `contract:`, its ledger key, not by its path.
    let root = git(&base, &["rev-parse", "--show-toplevel"])?
        .and_then(|o| String::from_utf8(o).ok())
        .map(|s| PathBuf::from(s.trim()))
        .ok_or_else(|| format!("{} is not in a git work tree", file.display()))?;
    let listed = git(&root, &["ls-tree", "-r", "-z", "--name-only", rev])?
        .ok_or_else(|| format!("{rev} is not a git revision here"))?;
    let mut found = Vec::new();
    for path in listed
        .split(|b| *b == 0)
        .filter_map(|p| std::str::from_utf8(p).ok())
    {
        if !path.ends_with("schema-contract.yaml") {
            continue;
        }
        let Some(bytes) = git_show(&root, rev, path)? else {
            continue;
        };
        if declared_name(&bytes).as_deref() == Some(name) {
            found.push((path.to_owned(), bytes));
        }
    }
    match found.as_slice() {
        [] => Ok(None),
        [(path, bytes)] => {
            let dir = Path::new(path)
                .parent()
                .map(Path::to_owned)
                .unwrap_or_default();
            let prefix = dir.to_string_lossy();
            let at = format!("{path} at {rev}");
            load_at(&root, rev, &prefix, bytes, &at).map(|c| Some((path.clone(), c)))
        }
        many => Err(format!(
            "{} files at {rev} declare contract {name}: {}; a contract name is its ledger key \
             and must be declared once",
            many.len(),
            many.iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The `contract:` a contract file declares, without loading its migrations.
fn declared_name(bytes: &[u8]) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Named {
        contract: String,
    }
    serde_norway::from_slice::<Named>(bytes)
        .ok()
        .map(|n| n.contract)
}

/// A contract at `rev` whose migrations are in `prefix` (relative to `dir`).
fn load_at(
    dir: &Path,
    rev: &str,
    prefix: &str,
    bytes: &[u8],
    at: &str,
) -> Result<Contract, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{at} is not UTF-8"))?;
    Contract::load(text, |p| {
        let path = if prefix.is_empty() {
            p.to_owned()
        } else {
            format!("{prefix}/{p}")
        };
        git_show(dir, rev, &path)?.ok_or_else(|| format!("{p} is absent at {rev}"))
    })
    .map_err(|problems| {
        format!(
            "{at} does not load: {}",
            problems
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    })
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
    let (was, old) = match base_contract(file, rev, &contract.name) {
        Ok(Some(found)) => found,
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
    let moved = if was == file.display().to_string() {
        String::new()
    } else {
        format!(" (moved from {was})")
    };
    let problems = contract.compatible_with(&old);
    if !problems.is_empty() {
        return refuse(
            problems
                .iter()
                .map(|p| format!("{} against {rev}{moved}: {p}", file.display())),
        );
    }
    println!(
        "ok {}: compatible with {rev}{moved} (level {} -> {})",
        file.display(),
        old.level(),
        contract.level()
    );
    ExitCode::SUCCESS
}

#[cfg(feature = "server")]
fn url(var: &str) -> Result<String, ExitCode> {
    std::env::var(var)
        .ok()
        .filter(|u| !u.is_empty())
        .ok_or_else(|| failed(format!("set {var} to the database URL")))
}

#[cfg(feature = "server")]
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
        Err(pg::Error::Failed(e)) => failed(seikika_store::schema_contract::redact(&e, &url)),
    }
}

/// Run one `seikika contract` subcommand and return its exit code.
pub fn run(command: Command) -> ExitCode {
    match command {
        Command::Check { file, against } => check(&file, against.as_deref()),
        #[cfg(feature = "server")]
        Command::Migrate {
            file,
            database_url_env,
        } => database(&file, &database_url_env, Role::Writer, true),
        #[cfg(feature = "server")]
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
