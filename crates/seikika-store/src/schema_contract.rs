//! Schema contracts (docs/design/schema-contracts.md): rules that let clients of different
//! versions share one database schema and still trust it. A contract file declares, for one
//! database schema, an append-only list of migrations and the relations they produce. Tables are
//! the writers' surface and views the readers'. Each migration says the oldest client level that
//! can still write (`minWriter`) and read (`minReader`) once it is applied, the way a schema
//! registry states compatibility. A client's level is the id of the newest migration in the
//! contract file it ships with.
//!
//! This module has no I/O: [`Contract::load`] takes a reader for the migration files, so the same
//! checks run on a working tree and on a file at a git revision. [`pg`] applies and verifies a
//! contract against Postgres.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;

#[cfg(feature = "postgres")]
pub mod pg;
mod redact;
mod sql;

pub use redact::redact;

/// One migration, with the SQL it runs and that SQL's SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    pub id: u32,
    pub description: String,
    /// The file, relative to the contract file's directory.
    pub file: String,
    pub sql: String,
    pub sha256: String,
    pub min_writer: u32,
    pub min_reader: u32,
}

/// Which side of the contract a relation belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Written by writers. Readers should not depend on it.
    Table,
    /// The read surface. Name a breaking change as a new view (`…_v2_…`) beside the old one.
    View,
}

impl Kind {
    /// The name contract files use: `table` or `view`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Table => "table",
            Kind::View => "view",
        }
    }
}

/// A relation the migrations produce, with the columns clients rely on and their Postgres types
/// as `format_type` prints them. A live relation may have more columns than it declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub kind: Kind,
    pub columns: Vec<(String, String)>,
}

/// A loaded, checked contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    pub name: String,
    /// The database schema the relations and the ledger live in.
    pub schema: String,
    /// The ledger table, in `schema`, that records applied migrations.
    pub ledger: String,
    pub migrations: Vec<Migration>,
    pub relations: BTreeMap<String, Relation>,
}

/// Who uses the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Writer,
    Reader,
}

impl Role {
    /// `writer` or `reader`, as the CLI takes them.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "writer" => Some(Role::Writer),
            "reader" => Some(Role::Reader),
            _ => None,
        }
    }

    /// The name `parse` accepts.
    pub fn name(self) -> &'static str {
        match self {
            Role::Writer => "writer",
            Role::Reader => "reader",
        }
    }

    fn level(self, m: &Migration) -> u32 {
        match self {
            Role::Writer => m.min_writer,
            Role::Reader => m.min_reader,
        }
    }
}

/// Why a contract or a change to it is not acceptable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// A short code, stable for tests and tools: `contract.name`, `migration.changed`, …
    pub code: &'static str,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

fn problem(code: &'static str, message: impl Into<String>) -> Problem {
    Problem {
        code,
        message: message.into(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawContract {
    contract: String,
    schema: String,
    ledger: String,
    migrations: Vec<RawMigration>,
    #[serde(default)]
    relations: BTreeMap<String, RawRelation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawMigration {
    id: u32,
    description: String,
    file: String,
    min_writer: u32,
    min_reader: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRelation {
    kind: Kind,
    columns: Vec<String>,
}

/// A name Postgres takes unquoted, so the contract never needs quoting rules: lowercase, at most
/// 63 bytes, and not a reserved keyword such as `user` or `order`.
pub fn identifier(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 63
        && !sql::reserved(s)
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn contract_name(s: &str) -> bool {
    let mut chars = s.chars();
    s.len() <= 63
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

fn relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

/// The SHA-256 of a migration's bytes, in lowercase hex.
pub fn checksum(sql: &[u8]) -> String {
    Sha256::digest(sql)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Contract {
    /// Parse a contract file and read its migrations with `read` (a path relative to the contract
    /// file's directory). Returns every problem rather than the first.
    pub fn load(
        text: &str,
        read: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, Vec<Problem>> {
        let raw: RawContract = serde_norway::from_str(text)
            .map_err(|e| vec![problem("contract.parse", e.to_string())])?;
        let mut out = Vec::new();
        if !contract_name(&raw.contract) {
            out.push(problem(
                "contract.name",
                format!(
                    "{:?} is not a contract name: lowercase letters, digits, '.', '_' and '-'",
                    raw.contract
                ),
            ));
        }
        for (what, name) in [("schema", &raw.schema), ("ledger", &raw.ledger)] {
            if !identifier(name) {
                out.push(problem(
                    "contract.identifier",
                    format!("{what} {name:?} is not an unquoted Postgres identifier"),
                ));
            }
        }
        let migrations = load_migrations(raw.migrations, &read, &mut out);
        let relations = load_relations(raw.relations, &mut out);
        if out.is_empty() {
            Ok(Contract {
                name: raw.contract,
                schema: raw.schema,
                ledger: raw.ledger,
                migrations,
                relations,
            })
        } else {
            Err(out)
        }
    }

    /// The client level this contract file stands for: its newest migration's id.
    pub fn level(&self) -> u32 {
        self.migrations.last().map_or(0, |m| m.id)
    }

    /// The oldest client level, for `role`, that the store still serves once every migration
    /// here is applied.
    pub fn floor(&self, role: Role) -> u32 {
        self.migrations
            .iter()
            .map(|m| role.level(m))
            .max()
            .unwrap_or(1)
    }

    /// The advisory lock key text: a migrator holds it exclusively, a guarded client shared.
    pub fn lock_key(&self) -> String {
        format!("seikika-contract:{}.{}", self.schema, self.name)
    }

    /// Why `self`, a newer version of `old`, would break clients of `old` without saying so.
    ///
    /// - The name, schema and ledger stay the same.
    /// - Applied migrations never change: `old`'s migrations are a prefix of `self`'s, with the
    ///   same descriptions, levels and checksums.
    /// - Removing or retyping a table column, or removing a table, breaks writers: a new migration
    ///   must raise `minWriter`. The same for views and `minReader`.
    /// - Declared relations change only with a new migration.
    pub fn compatible_with(&self, old: &Contract) -> Vec<Problem> {
        let mut out = Vec::new();
        for (what, a, b) in [
            ("contract", &old.name, &self.name),
            ("schema", &old.schema, &self.schema),
            ("ledger", &old.ledger, &self.ledger),
        ] {
            if a != b {
                out.push(problem(
                    "contract.renamed",
                    format!("{what} changed from {a} to {b}: start a new contract instead"),
                ));
            }
        }
        for (i, was) in old.migrations.iter().enumerate() {
            let Some(now) = self.migrations.get(i) else {
                out.push(problem(
                    "migration.removed",
                    format!("migration {} was removed; applied migrations stay", was.id),
                ));
                continue;
            };
            let mut changed = Vec::new();
            if now.sha256 != was.sha256 {
                changed.push("its SQL");
            }
            if now.description != was.description {
                changed.push("its description");
            }
            if now.min_writer != was.min_writer || now.min_reader != was.min_reader {
                changed.push("its levels");
            }
            if !changed.is_empty() {
                out.push(problem(
                    "migration.changed",
                    format!(
                        "migration {} changed {}: databases that applied it would drift; \
                         add migration {} instead",
                        was.id,
                        changed.join(" and "),
                        self.level().max(old.level()) + 1
                    ),
                ));
            }
        }
        let added = self.migrations.len() > old.migrations.len();
        if self.relations != old.relations && !added {
            out.push(problem(
                "relation.unmigrated",
                "the declared relations changed without a new migration",
            ));
        }
        for (role, kind, field) in [
            (Role::Writer, Kind::Table, "minWriter"),
            (Role::Reader, Kind::View, "minReader"),
        ] {
            let breaks = breaking(old, self, kind);
            if !breaks.is_empty() && self.floor(role) <= old.floor(role) {
                out.push(problem(
                    "relation.breaking",
                    format!(
                        "{} breaks {}s at level {}: give the new migration {field} {} or more, \
                         or keep the old {}s beside new ones",
                        breaks.join("; "),
                        role.name(),
                        old.floor(role),
                        old.level() + 1,
                        kind.name()
                    ),
                ));
            }
        }
        out
    }
}

/// Each migration with its SQL and checksum, and the problems with the list.
fn load_migrations(
    raw: Vec<RawMigration>,
    read: &impl Fn(&str) -> Result<Vec<u8>, String>,
    out: &mut Vec<Problem>,
) -> Vec<Migration> {
    if raw.is_empty() {
        out.push(problem("migration.none", "a contract needs a migration"));
    }
    let mut migrations = Vec::new();
    let (mut writer, mut reader) = (1, 1);
    for (i, m) in raw.into_iter().enumerate() {
        let expected = i as u32 + 1;
        let at = format!("migration {}", m.id);
        if m.id != expected {
            out.push(problem(
                "migration.id",
                format!("{at}: ids count up from 1 without gaps; expected {expected}"),
            ));
        }
        for (what, level, floor) in [
            ("minWriter", m.min_writer, writer),
            ("minReader", m.min_reader, reader),
        ] {
            if level < floor || level > m.id {
                out.push(problem(
                    "migration.level",
                    format!(
                        "{at}: {what} {level} must be between the previous migration's \
                         {floor} and the migration's own id {}",
                        m.id
                    ),
                ));
            }
        }
        writer = writer.max(m.min_writer);
        reader = reader.max(m.min_reader);
        if !relative(&m.file) {
            out.push(problem(
                "migration.file",
                format!(
                    "{at}: {:?} is not a relative path inside the contract",
                    m.file
                ),
            ));
            continue;
        }
        match migration_sql(&m.file, read) {
            Ok(sql) => migrations.push(Migration {
                id: m.id,
                description: m.description,
                sha256: checksum(sql.as_bytes()),
                sql,
                file: m.file,
                min_writer: m.min_writer,
                min_reader: m.min_reader,
            }),
            Err((code, e)) => out.push(problem(code, format!("{at}: {e}"))),
        }
    }
    migrations
}

/// A migration file's SQL, or the problem's code and message: it must be non-empty UTF-8 with
/// LF line endings and no BOM, and must not control the migrator's transaction.
fn migration_sql(
    file: &str,
    read: &impl Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<String, (&'static str, String)> {
    let sql = read(file)
        .and_then(|b| String::from_utf8(b).map_err(|_| format!("{file} is not UTF-8")))
        .map_err(|e| ("migration.file", e))?;
    if sql.trim().is_empty() {
        return Err(("migration.file", format!("{file} is empty")));
    }
    // The checksum is of the bytes as they are; a checkout that turned LF into CRLF would
    // otherwise read as drift against every live store, far from its cause.
    if sql.contains('\r') || sql.starts_with('\u{feff}') {
        return Err((
            "migration.bytes",
            format!(
                "{file} has a carriage return or a byte order mark; save it with LF line \
                 endings and no BOM (`*.sql text eol=lf` in .gitattributes)"
            ),
        ));
    }
    if let Some(why) = sql::outside_transaction(&sql) {
        return Err(("migration.transaction", format!("{file}: {why}")));
    }
    Ok(sql)
}

/// The declared relations, and the problems with them.
fn load_relations(
    raw: BTreeMap<String, RawRelation>,
    out: &mut Vec<Problem>,
) -> BTreeMap<String, Relation> {
    let mut relations = BTreeMap::new();
    for (name, r) in raw {
        if !identifier(&name) {
            out.push(problem(
                "relation.name",
                format!("{name:?} is not an unquoted Postgres identifier"),
            ));
        }
        let mut columns: Vec<(String, String)> = Vec::new();
        for c in &r.columns {
            let parsed = c
                .split_once(' ')
                .map(|(n, t)| (n.to_owned(), t.trim().to_owned()));
            match parsed {
                Some((n, t)) if identifier(&n) && !t.is_empty() => {
                    if columns.iter().any(|(seen, _)| *seen == n) {
                        out.push(problem(
                            "relation.column",
                            format!("{name}: column {n} is declared twice"),
                        ));
                    }
                    columns.push((n, t));
                }
                _ => out.push(problem(
                    "relation.column",
                    format!("{name}: {c:?} is not \"<column> <type>\""),
                )),
            }
        }
        if columns.is_empty() {
            out.push(problem(
                "relation.column",
                format!("{name}: declare the columns clients rely on"),
            ));
        }
        relations.insert(
            name,
            Relation {
                kind: r.kind,
                columns,
            },
        );
    }
    relations
}

/// The removals and retypes between `old` and `new` among relations of `kind`.
fn breaking(old: &Contract, new: &Contract, kind: Kind) -> Vec<String> {
    let mut out = Vec::new();
    for (name, was) in old.relations.iter().filter(|(_, r)| r.kind == kind) {
        let Some(now) = new.relations.get(name).filter(|r| r.kind == kind) else {
            out.push(format!("{} {name} is gone", kind.name()));
            continue;
        };
        for (column, ty) in &was.columns {
            match now.columns.iter().find(|(c, _)| c == column) {
                None => out.push(format!("{name}.{column} is gone")),
                Some((_, t)) if t != ty => {
                    out.push(format!("{name}.{column} changed from {ty} to {t}"))
                }
                Some(_) => {}
            }
        }
    }
    out
}

/// A migration the ledger says was applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub id: u32,
    pub sha256: String,
    pub min_writer: u32,
    pub min_reader: u32,
}

/// Why a client at `contract`'s level must not use a store whose ledger reads `applied`, or which
/// of `contract`'s migrations it still lacks. A ledger ahead of the client is fine while its
/// migrations still admit the client's level for `role`.
pub fn admits(contract: &Contract, applied: &[Applied], role: Role) -> Result<(), Problem> {
    for (i, a) in applied.iter().enumerate() {
        if a.id != i as u32 + 1 {
            return Err(problem(
                "ledger.gap",
                format!("the ledger skips from migration {} to {}", i, a.id),
            ));
        }
        if let Some(m) = contract.migrations.get(i)
            && m.sha256 != a.sha256
        {
            return Err(problem(
                "ledger.drift",
                format!(
                    "migration {} was applied with SHA-256 {} but this contract's is {}",
                    a.id, a.sha256, m.sha256
                ),
            ));
        }
    }
    let level = contract.level();
    let needed = applied
        .iter()
        .map(|a| match role {
            Role::Writer => a.min_writer,
            Role::Reader => a.min_reader,
        })
        .max()
        .unwrap_or(1);
    if needed > level {
        return Err(problem(
            "ledger.newer",
            format!(
                "the store needs a {} at contract level {needed} or later; this one is at {level}",
                role.name()
            ),
        ));
    }
    if (applied.len() as u32) < level {
        return Err(problem(
            "ledger.behind",
            format!(
                "the store has migrations up to {}; this {} needs {level}: migrate first",
                applied.len(),
                role.name()
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
