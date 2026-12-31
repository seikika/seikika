//! Compile against empty tables first. The SQLite authorizer records the physical
//! relations behind views, and denies non-read operations during both passes.

use super::{Result, Snapshot, live::Reads};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, functions::FunctionFlags, limits::Limit, types::ValueRef};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

const TABLES: &[(&str, &str)] = &[
    (
        "evidence.observations",
        "resource observed_at cached data error",
    ),
    ("evidence.results", "standard result"),
    (
        "catalog.entities",
        "id kind fields provenance snapshot github_repository",
    ),
    (
        "federation.panels",
        "portal subject panel live title status url sources",
    ),
    ("catalog.relations", "source relation target"),
    (
        "catalog.records",
        "connector kind external_id data observed_at",
    ),
    (
        "standards.assessments",
        "standard subject level rule outcome",
    ),
    ("workspace.files", "path"),
    ("github.repo_keys", "full_name"),
    ("argocd.app_keys", "name"),
    ("federation.entities", "portal snapshot id kind fields"),
    (
        "federation.assessments",
        "portal snapshot standard subject level failing",
    ),
    ("federation.levels", "portal snapshot standard level total"),
];

const VIEWS:&[(&str,&str)]=&[
    ("catalog.services", "SELECT id, coalesce(fields->>'title',fields->>'name',id) AS name,
    coalesce(fields->>'$.ownership.owner',fields->>'owner') AS owner,
    fields->>'tier' AS tier,fields->>'lifecycle' AS lifecycle,
    coalesce(github_repository,fields->>'fullName',fields->>'repository') AS repository,
    fields->>'argocdApplication' AS argocd_application, fields, provenance, snapshot
    FROM entities WHERE kind IN ('Repository','Service','Component')"),
    ("github.repositories","SELECT full_name, observe('repository',full_name)->>'default_branch' AS default_branch,
    observe('repository',full_name)->>'archived' AS archived FROM repo_keys"),
    ("github.branch_protection","SELECT full_name, observe('protection',full_name)->>'required_approvals' AS required_approvals,
    observe('protection',full_name)->>'requires_reviews' AS requires_reviews FROM repo_keys"),
    ("argocd.applications","SELECT name,observe('application',name)->>'health_status' AS health_status,
    observe('application',name)->>'sync_status' AS sync_status FROM app_keys"),
];

pub(super) struct Database(Connection);

pub(super) fn schema() -> Value {
    let mut schema = json!({});
    for (name, columns) in TABLES {
        if !name.ends_with("_keys") {
            schema[*name] = json!(columns.split_whitespace().collect::<Vec<_>>())
        }
    }
    if let Ok(db) = Database::new() {
        for (name, _) in VIEWS {
            if let Ok(stmt) = db.0.prepare(&format!("SELECT * FROM {name}")) {
                schema[*name] = json!(stmt.column_names().collect::<Vec<_>>());
            }
        }
    }
    schema
}

fn authorize(ctx: AuthContext<'_>, tables: &Mutex<BTreeSet<String>>) -> Authorization {
    use Authorization::{Allow, Deny};
    match ctx.action {
        AuthAction::Select => Allow,
        AuthAction::Read { table_name, .. } => {
            if let Some((name, _)) = TABLES.iter().find(|(n, _)| {
                n.split_once('.').is_some_and(|(db, t)| {
                    t == table_name && ctx.database_name.is_none_or(|s| s == db)
                })
            }) && let Ok(mut set) = tables.lock()
            {
                set.insert((*name).to_owned());
                return Allow;
            }
            if VIEWS
                .iter()
                .any(|(n, _)| n.ends_with(&format!(".{table_name}")))
            {
                Allow
            } else {
                Deny
            }
        }
        AuthAction::Function { function_name } => {
            match function_name.to_ascii_lowercase().as_str() {
                "observe"
                    if matches!(
                        ctx.accessor,
                        Some("repositories" | "branch_protection" | "applications")
                    ) =>
                {
                    Allow
                }
                "count" | "sum" | "total" | "avg" | "min" | "max" | "lower" | "upper"
                | "length" | "substr" | "coalesce" | "ifnull" | "nullif" | "iif" | "trim"
                | "replace" | "abs" | "round" | "like" | "glob" | "json" | "json_extract"
                | "json_type" | "json_array_length" | "json_valid" | "->" | "->>"
                | "group_concat" | "typeof" | "instr" | "row_number" | "rank" => Allow,
                _ => Deny,
            }
        }
        _ => Deny,
    }
}

impl Database {
    pub(super) fn new() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA temp_store=MEMORY;")?;
        for name in [
            "catalog",
            "workspace",
            "standards",
            "github",
            "argocd",
            "federation",
            "evidence",
        ] {
            db.execute(&format!("ATTACH ':memory:' AS {name}"), [])?;
        }
        for (name, cols) in TABLES {
            let columns = cols
                .split_whitespace()
                .map(|s| if s == "total" { "total INTEGER" } else { s })
                .collect::<Vec<_>>()
                .join(",");
            db.execute(&format!("CREATE TABLE {name} ({columns})"), [])?;
        }
        db.create_scalar_function("observe", 2, FunctionFlags::SQLITE_UTF8, |_| {
            Ok(None::<String>)
        })?;
        for (name, sql) in VIEWS {
            db.execute(&format!("CREATE VIEW {name} AS {sql}"), [])?;
        }
        db.set_limit(Limit::SQLITE_LIMIT_SQL_LENGTH, 65536)?;
        db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 8 * 1024 * 1024)?;
        db.set_limit(Limit::SQLITE_LIMIT_COLUMN, 128)?;
        db.set_limit(Limit::SQLITE_LIMIT_EXPR_DEPTH, 64)?;
        Ok(Self(db))
    }

    fn protect(&mut self) -> Result<Arc<Mutex<BTreeSet<String>>>> {
        let tables = Arc::new(Mutex::new(BTreeSet::new()));
        let track = tables.clone();
        self.0
            .authorizer(Some(move |ctx: AuthContext<'_>| authorize(ctx, &track)))?;
        Ok(tables)
    }

    pub(super) fn plan(&mut self, sql: &str) -> Result<BTreeSet<String>> {
        let tables = self.protect()?;
        {
            let stmt = self.0.prepare(sql)?;
            if !stmt.readonly() || stmt.parameter_count() != 0 || stmt.column_count() == 0 {
                return Err("expected a read-only query without parameters".into());
            }
            if stmt.column_names().collect::<BTreeSet<_>>().len() != stmt.column_count() {
                return Err("duplicate output column, use AS to give each a unique name".into());
            }
        }
        self.0
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
        Ok(tables
            .lock()
            .map_err(|_| "could not inspect source plan")?
            .clone())
    }

    pub(super) fn explain(&mut self, sql: &str) -> Result<Vec<Value>> {
        self.protect()?;
        self.query(&format!("EXPLAIN QUERY PLAN {sql}"))
    }

    fn insert(&mut self, plan: &BTreeSet<String>, snapshot: &Snapshot) -> Result<()> {
        let tx = self.0.transaction()?;
        for (name, cols) in TABLES {
            if !plan.contains(*name) {
                continue;
            }
            let rows = snapshot
                .tables
                .get(*name)
                .ok_or_else(|| format!("{name} is absent from this snapshot"))?;
            let params = vec!["?"; cols.split_whitespace().count()].join(",");
            let mut stmt = tx.prepare(&format!("INSERT INTO {name} VALUES ({params})"))?;
            for row in rows {
                use rusqlite::types::Value as Cell;
                let values = row.iter().map(|v| match v {
                    Value::Null => Cell::Null,
                    Value::String(s) => Cell::Text(s.clone()),
                    Value::Bool(b) => Cell::Integer(i64::from(*b)),
                    Value::Number(n) => n
                        .as_i64()
                        .map_or_else(|| Cell::Text(n.to_string()), Cell::Integer),
                    v => Cell::Text(v.to_string()),
                });
                stmt.execute(rusqlite::params_from_iter(values))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub(super) fn evaluate(
        &mut self,
        sql: &str,
        plan: &BTreeSet<String>,
        snapshot: &mut Snapshot,
        reads: &mut Reads,
    ) -> Result<Vec<Value>> {
        self.insert(plan, snapshot)?;
        let cache = Arc::new(Mutex::new(std::mem::take(&mut snapshot.observations)));
        let observations = cache.clone();
        let client = reads.clone();
        self.0
            .create_scalar_function("observe", 2, FunctionFlags::SQLITE_UTF8, move |args| {
                let source = args.get::<String>(0)?;
                let key = args.get::<String>(1)?;
                let mut cache = observations
                    .lock()
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                client
                    .observe(&source, &key, &mut cache)
                    .map_err(|e| rusqlite::Error::UserFunctionError(e.to_string().into()))
            })?;
        self.0.execute_batch("PRAGMA query_only=ON;")?;
        self.protect()?;
        let mut ticks = 0;
        self.0.progress_handler(
            1000,
            Some(move || {
                ticks += 1;
                ticks > 50000
            }),
        )?;
        let rows = self.query(sql)?;
        snapshot.observations =
            std::mem::take(&mut *cache.lock().map_err(|_| "observation cache unavailable")?);
        Ok(rows)
    }

    fn query(&self, sql: &str) -> Result<Vec<Value>> {
        let mut stmt = self.0.prepare(sql)?;
        let names = stmt.column_names().map(str::to_owned).collect::<Vec<_>>();
        let mut rows = stmt.query([])?;
        let mut output = Vec::new();
        let mut bytes = 0;
        while let Some(row) = rows.next()? {
            let mut record = json!({});
            for (index, name) in names.iter().enumerate() {
                record[name] = match row.get_ref(index)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => json!(n),
                    ValueRef::Real(n) if n.is_finite() => json!(n),
                    ValueRef::Text(s) => json!(std::str::from_utf8(s)?),
                    _ => return Err("expected finite numbers or UTF-8 text".into()),
                };
            }
            bytes += record.to_string().len();
            if output.len() >= 100000 || bytes > 32 * 1024 * 1024 {
                return Err("result too large, narrow the query".into());
            }
            output.push(record);
        }
        Ok(output)
    }
}
