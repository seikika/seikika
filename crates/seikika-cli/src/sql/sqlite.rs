//! Private in-memory SQLite. Compile through an authorizer before acquisition.
//! Only host code may attach databases, populate tables or resolve live keys.
use super::{
    Result, Snapshot,
    backend::{Backend, SERVICES, TABLES},
    external::{self, Kind},
    grammar,
    live::Reads,
};
use rusqlite::{
    Connection,
    config::DbConfig,
    functions::FunctionFlags,
    hooks::{AuthAction, AuthContext, Authorization},
    limits::Limit,
    types::{Value as Cell, ValueRef},
};
use serde_json::{Value, json};
use sqlparser::ast::{self, VisitMut, VisitorMut};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ops::ControlFlow,
    sync::{Arc, Mutex},
};

const VIEWS:&[(&str,&str)]=&[
    ("catalog.services", SERVICES),
    ("github.repositories","SELECT full_name, observe('repository',full_name,'default_branch') AS default_branch,
    observe('repository',full_name,'archived') AS archived FROM repo_keys"),
    ("github.branch_protection","SELECT full_name, observe('protection',full_name,'required_approvals') AS required_approvals,
    observe('protection',full_name,'requires_reviews') AS requires_reviews FROM repo_keys"),
    ("argocd.applications","SELECT name,observe('application',name,'health_status') AS health_status,
    observe('application',name,'sync_status') AS sync_status FROM app_keys"),
];

const KEYS: &[(&str, &str)] = &[
    ("github.repo_keys", "full_name"),
    ("argocd.app_keys", "name"),
];

fn physical() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    TABLES
        .iter()
        .filter(|(name, _)| !VIEWS.iter().any(|(view, _)| view == name))
        .chain(KEYS)
}

fn authorize(
    ctx: AuthContext<'_>,
    tables: &Mutex<BTreeSet<String>>,
    ctes: &BTreeSet<String>,
) -> Authorization {
    use Authorization::{Allow, Deny};
    match ctx.action {
        AuthAction::Select => Allow,
        AuthAction::Read {
            table_name,
            column_name,
        } => {
            let Some(db) = ctx.database_name else {
                // SQLite reports COUNT(*) and EXISTS on a CTE as a read of
                // "" with no database. Physical reads still need their grants.
                return if column_name.is_empty() && ctes.contains(&table_name.to_ascii_lowercase())
                {
                    Allow
                } else {
                    Deny
                };
            };
            let name = format!("{db}.{table_name}");
            if VIEWS.iter().any(|(view, _)| *view == name) {
                return Allow;
            }
            if db != "byo" && !physical().any(|(table, _)| *table == name) {
                return Deny;
            }
            if db == "byo" && table_name.starts_with("sqlite_") {
                return Deny;
            }
            if let Ok(mut set) = tables.lock() {
                set.insert(name);
                Allow
            } else {
                Deny
            }
        }
        AuthAction::Function { function_name } => match function_name.to_ascii_lowercase().as_str()
        {
            "observe"
                if matches!(
                    ctx.accessor,
                    Some("repositories" | "branch_protection" | "applications")
                ) =>
            {
                Allow
            }
            "checked_compare" | "checked_between" | "checked_i32" | "checked_i64" | "count"
            | "sum" | "avg" | "min" | "max" | "lower" | "upper" | "length" | "substr"
            | "substring" | "coalesce" | "nullif" | "trim" | "replace" | "abs" | "round"
            | "like" | "json_extract" | "json_raw" | "string_agg" | "concat" | "instr"
            | "row_number" | "rank" => Allow,
            _ => Deny,
        },
        _ => Deny,
    }
}

// SQLite accepts column aliases on a VALUES CTE but not a derived VALUES table.
#[derive(Default)]
struct Aliases {
    queries: usize,
    ctes: BTreeSet<String>,
}
impl VisitorMut for Aliases {
    type Break = &'static str;
    fn pre_visit_query(&mut self, query: &mut ast::Query) -> ControlFlow<Self::Break> {
        self.queries += 1;
        if let Some(with) = &query.with {
            self.ctes.extend(
                with.cte_tables
                    .iter()
                    .map(|cte| cte.alias.name.value.to_ascii_lowercase()),
            );
        }
        ControlFlow::Continue(())
    }
    // Preserve text extraction, then apply numeric coercion where the
    // comparison supplies a numeric type.
    fn post_visit_expr(&mut self, e: &mut ast::Expr) -> ControlFlow<Self::Break> {
        // Native SQLite silently turns invalid text into zero and clamps
        // overflows. Validate before applying the affinity of the outer cast.
        if let ast::Expr::Cast {
            expr, data_type, ..
        } = e
        {
            use ast::DataType::*;
            let name = match data_type {
                Int(None) | Integer(None) => Some("checked_i32"),
                BigInt(None) => Some("checked_i64"),
                Text | Varchar(_) | Char(_) => None,
                _ => {
                    return ControlFlow::Break(
                        "unsupported SQLite cast, use INTEGER, BIGINT or TEXT",
                    );
                }
            };
            if let Some(name) = name {
                **expr = grammar::call(name, [&mut *expr]);
            }
        }
        if let ast::Expr::Function(f) = e
            && f.name.to_string().eq_ignore_ascii_case("json_extract")
        {
            let expr = Box::new(std::mem::replace(
                e,
                ast::Expr::Value(ast::Value::Null.into()),
            ));
            *e = ast::Expr::Cast {
                kind: ast::CastKind::Cast,
                expr,
                data_type: ast::DataType::Text,
                format: None,
            };
        }
        numeric_comparison(e);
        ControlFlow::Continue(())
    }
    fn post_visit_table_factor(&mut self, t: &mut ast::TableFactor) -> ControlFlow<Self::Break> {
        if let ast::TableFactor::Derived {
            subquery,
            alias: Some(alias),
            ..
        } = t
            && !alias.columns.is_empty()
            && matches!(*subquery.body, ast::SetExpr::Values(_))
        {
            alias.explicit = false;
            self.ctes.insert(alias.name.value.to_ascii_lowercase());
            let sql = format!("WITH {alias} AS ({subquery}) SELECT * FROM {}", alias.name);
            let Ok((ast::Statement::Query(q), _)) = grammar::parse(&sql) else {
                return ControlFlow::Break("unsupported VALUES alias");
            };
            *subquery = q;
            alias.columns.clear();
        }
        ControlFlow::Continue(())
    }
}

// SQLite sorts all numbers before text in expressions without affinity.
// Decide using the runtime types so a CTE or arithmetic cannot change the
// verdict. Keep bare column equijoins available to the SQLite index planner.
fn numeric_comparison(e: &mut ast::Expr) {
    use ast::{BinaryOperator as Op, Expr};
    let column = |v: &Expr| matches!(v, Expr::Identifier(_) | Expr::CompoundIdentifier(_));
    let number = |n: &str| Expr::Value(ast::Value::Number(n.into(), false).into());
    match e {
        Expr::BinaryOp { op, left, right }
            if matches!(
                op,
                Op::Eq | Op::NotEq | Op::Gt | Op::Lt | Op::GtEq | Op::LtEq
            ) && !(*op == Op::Eq && column(left) && column(right)) =>
        {
            **left = grammar::call("checked_compare", [&mut *left, &mut *right]);
            **right = number("0");
        }
        Expr::Between {
            expr,
            low,
            high,
            negated,
        } => {
            *e = Expr::BinaryOp {
                left: Box::new(grammar::call("checked_between", [expr, low, high])),
                op: Op::Eq,
                right: Box::new(number(if *negated { "0" } else { "1" })),
            };
        }
        _ => {}
    }
}

// A rounded f64 comparison would equate adjacent counts above 2^53.
// The wider integer also covers both endpoints when a float is out of range.
fn int_float_cmp(integer: i64, real: f64) -> std::cmp::Ordering {
    i128::from(integer)
        .cmp(&(real as i128))
        .then_with(|| 0.0_f64.partial_cmp(&real.fract()).expect("finite number"))
}

fn compare(left: ValueRef<'_>, right: ValueRef<'_>) -> rusqlite::Result<Option<i32>> {
    use Cell::{Integer, Real};
    let order = match (left, right) {
        (ValueRef::Null, _) | (_, ValueRef::Null) => return Ok(None),
        (ValueRef::Text(a), ValueRef::Text(b)) => a.cmp(b),
        _ => match (checked_numeric(left)?, checked_numeric(right)?) {
            (Integer(a), Integer(b)) => a.cmp(&b),
            (Real(a), Real(b)) => a.partial_cmp(&b).expect("finite numbers"),
            (Integer(a), Real(b)) => int_float_cmp(a, b),
            (Real(a), Integer(b)) => int_float_cmp(b, a).reverse(),
            _ => unreachable!("validated non-null numbers"),
        },
    };
    Ok(Some(order as i32))
}

fn between(args: &mut rusqlite::functions::Context<'_>) -> rusqlite::Result<Option<bool>> {
    let value = args.get_raw(0);
    // SQL three-valued AND: false takes precedence over unknown.
    let lower = compare(value, args.get_raw(1))?.map(|n| n >= 0);
    let upper = compare(value, args.get_raw(2))?.map(|n| n <= 0);
    Ok(match (lower, upper) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    })
}

fn checked_numeric(value: ValueRef<'_>) -> rusqlite::Result<Cell> {
    match value {
        ValueRef::Null => return Ok(Cell::Null),
        ValueRef::Integer(n) => return Ok(Cell::Integer(n)),
        ValueRef::Real(n) if n.is_finite() => return Ok(Cell::Real(n)),
        ValueRef::Text(bytes) => {
            if let Ok(s) = std::str::from_utf8(bytes) {
                if let Ok(n) = s.parse::<i64>() {
                    return Ok(Cell::Integer(n));
                }
                if s.contains(['.', 'e', 'E'])
                    && let Ok(n) = s.parse::<f64>()
                    && n.is_finite()
                {
                    return Ok(Cell::Real(n));
                }
            }
        }
        _ => {}
    }
    Err(rusqlite::Error::UserFunctionError(
        "invalid or out-of-range number in comparison".into(),
    ))
}

type Observations = Arc<Mutex<Option<(Reads, BTreeMap<String, Value>)>>>;

fn functions(db: &Connection, live: Observations) -> Result<()> {
    let utf8 = FunctionFlags::SQLITE_UTF8;
    db.create_scalar_function(
        "checked_compare",
        2,
        utf8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |args| compare(args.get_raw(0), args.get_raw(1)),
    )?;
    db.create_scalar_function(
        "checked_between",
        3,
        utf8 | FunctionFlags::SQLITE_DETERMINISTIC,
        between,
    )?;
    for name in ["checked_i32", "checked_i64"] {
        db.create_scalar_function(
            name,
            1,
            utf8 | FunctionFlags::SQLITE_DETERMINISTIC,
            move |args| {
                let number = match args.get_raw(0) {
                    ValueRef::Null => return Ok(None),
                    ValueRef::Integer(n) => Some(n),
                    ValueRef::Text(bytes) => std::str::from_utf8(bytes)
                        .ok()
                        .and_then(|s| s.parse::<i64>().ok()),
                    _ => None,
                };
                number
                    .filter(|&n| name == "checked_i64" || i32::try_from(n).is_ok())
                    .map(Some)
                    .ok_or_else(|| {
                        rusqlite::Error::UserFunctionError("invalid or out-of-range integer".into())
                    })
            },
        )?;
    }
    db.create_scalar_function("observe", 3, utf8, move |args| {
        let source = args.get::<String>(0)?;
        let Some(key) = args.get::<Option<String>>(1)? else {
            return Ok(Cell::Null);
        };
        let field = args.get::<String>(2)?;
        let mut guard = live.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
        let (reads, cache) = guard.as_mut().ok_or(rusqlite::Error::InvalidQuery)?;
        let data = reads
            .observe(&source, &key, cache)
            .map_err(|e| rusqlite::Error::UserFunctionError(e.to_string().into()))?;
        Ok(cell(&data[field]))
    })?;
    for (name, raw) in [("json_extract", false), ("json_raw", true)] {
        db.create_scalar_function(
            name,
            2,
            utf8 | FunctionFlags::SQLITE_DETERMINISTIC,
            move |args| match (
                args.get::<Option<String>>(0)?,
                args.get::<Option<String>>(1)?,
            ) {
                (Some(s), Some(k)) => grammar::extract(&s, &k, raw)
                    .map_err(|e| rusqlite::Error::UserFunctionError(e.into())),
                _ => Ok(None),
            },
        )?;
    }
    Ok(())
}

fn cell(v: &Value) -> Cell {
    match v {
        Value::Null => Cell::Null,
        Value::String(s) => Cell::Text(s.clone()),
        Value::Bool(b) => Cell::Integer(i64::from(*b)),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| Cell::Text(n.to_string()), Cell::Integer),
        v => Cell::Text(v.to_string()),
    }
}

// Amortize SQLite VM startup across a bounded group of paths. Keep filenames
// as parameters, including newlines and quotes. Prepare at most two statements.
fn insert_checkout(tx: &rusqlite::Transaction<'_>, paths: &str) -> Result<()> {
    const GROUP: usize = 128;
    let insert = |n| {
        let values = vec!["(?)"; n].join(",");
        tx.prepare(&format!(
            "INSERT INTO workspace.files(path) VALUES {values}"
        ))
    };
    let mut paths = paths.split_terminator('\0');
    let mut group = Vec::with_capacity(GROUP);
    group.extend(paths.by_ref().take(GROUP));
    if group.len() == GROUP {
        let mut stmt = insert(GROUP)?;
        while group.len() == GROUP {
            stmt.execute(rusqlite::params_from_iter(&group))?;
            group.clear();
            group.extend(paths.by_ref().take(GROUP));
        }
    }
    if !group.is_empty() {
        insert(group.len())?.execute(rusqlite::params_from_iter(group))?;
    }
    Ok(())
}

pub(super) struct Database {
    db: Connection,
    live: Observations,
    loaded: BTreeSet<String>,
    plans: VecDeque<(String, BTreeSet<String>)>,
    registered: std::cell::RefCell<BTreeSet<String>>,
    count: usize,
    bytes: usize,
}

impl Database {
    pub(super) fn new() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
        db.execute_batch("PRAGMA temp_store=MEMORY; PRAGMA case_sensitive_like=ON;")?;
        for name in [
            "catalog",
            "workspace",
            "standards",
            "github",
            "argocd",
            "federation",
            "evidence",
            "byo",
        ] {
            db.execute(&format!("ATTACH ':memory:' AS {name}"), [])?;
        }
        for (name, cols) in physical() {
            if *name == "workspace.files" {
                db.execute(
                    "CREATE TABLE workspace.files (path TEXT PRIMARY KEY) WITHOUT ROWID",
                    [],
                )?;
                continue;
            }
            let columns = cols
                .split_whitespace()
                .map(|column| {
                    let ty = match (*name, column) {
                        ("evidence.observations", "cached" | "observed_at")
                        | ("federation.levels", "total")
                        | ("federation.panels", "live") => "INTEGER",
                        _ => "TEXT",
                    };
                    format!("{column} {ty}")
                })
                .collect::<Vec<_>>()
                .join(",");
            db.execute(&format!("CREATE TABLE {name} ({columns})"), [])?;
        }
        let live = Observations::default();
        functions(&db, live.clone())?;
        for (name, sql) in VIEWS {
            db.execute(&format!("CREATE VIEW {name} AS {sql}"), [])?;
        }
        db.set_limit(Limit::SQLITE_LIMIT_SQL_LENGTH, 65536)?;
        db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 8 * 1024 * 1024)?;
        db.set_limit(Limit::SQLITE_LIMIT_COLUMN, 128)?;
        db.set_limit(Limit::SQLITE_LIMIT_EXPR_DEPTH, 64)?;
        Ok(Self {
            db,
            live,
            loaded: BTreeSet::new(),
            plans: VecDeque::new(),
            registered: Default::default(),
            count: 0,
            bytes: 0,
        })
    }

    pub(super) fn projection(&self) -> Result<Vec<String>> {
        let (sql, _) = self.plans.back().ok_or("missing plan")?;
        Ok(self
            .db
            .prepare(sql)?
            .column_names()
            .map(str::to_owned)
            .collect())
    }

    fn protect(&mut self, ctes: BTreeSet<String>) -> Result<Arc<Mutex<BTreeSet<String>>>> {
        let tables = Arc::new(Mutex::new(BTreeSet::new()));
        let track = tables.clone();
        self.db.authorizer(Some(move |ctx: AuthContext<'_>| {
            authorize(ctx, &track, &ctes)
        }))?;
        Ok(tables)
    }

    fn insert(&mut self, plan: &BTreeSet<String>, snapshot: &Snapshot) -> Result<()> {
        let tx = self.db.transaction()?;
        for name in plan {
            if !self.loaded.insert(name.clone()) {
                continue;
            }
            let rows = snapshot
                .tables
                .get(name)
                .ok_or_else(|| format!("{name} is absent from this snapshot"))?;
            if name == "workspace.files"
                && let Some(paths) = &snapshot.checkout
            {
                insert_checkout(&tx, paths)?;
                continue;
            }
            let width = physical()
                .find(|(table, _)| *table == name)
                .map(|(_, cols)| cols.split_whitespace().count())
                .or_else(|| snapshot.schemas.get(name).map(BTreeMap::len))
                .ok_or("invalid input schema")?;
            let params = vec!["?"; width].join(",");
            let (db, table) = name.split_once('.').ok_or("invalid table")?;
            let mut stmt =
                tx.prepare(&format!("INSERT INTO {db}.\"{table}\" VALUES ({params})"))?;
            for row in rows {
                stmt.execute(rusqlite::params_from_iter(row.iter().map(cell)))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn query(&mut self, sql: &str) -> Result<Vec<Value>> {
        let mut stmt = self.db.prepare(sql)?;
        let names = stmt.column_names().map(str::to_owned).collect::<Vec<_>>();
        let mut rows = stmt.query([])?;
        let mut output = Vec::new();
        while let Some(row) = rows.next()? {
            let mut record = json!({});
            for (index, name) in names.iter().enumerate() {
                record[name] = match row.get_ref(index)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => json!(n),
                    ValueRef::Real(n) if n.is_finite() => serde_json::from_str(&n.to_string())?,
                    ValueRef::Text(s) => json!(std::str::from_utf8(s)?),
                    _ => return Err("expected finite numbers or UTF-8 text".into()),
                };
            }
            self.count += 1;
            self.bytes += record.to_string().len();
            if self.count > 100000 || self.bytes > 32 * 1024 * 1024 {
                return Err("result too large, narrow the query".into());
            }
            output.push(record);
        }
        Ok(output)
    }
}

impl Backend for Database {
    fn register(&self, name: &str, columns: &BTreeMap<String, Kind>) -> Result<()> {
        external::validate(name, columns)?;
        self.registered
            .borrow_mut()
            .insert(name[4..].to_ascii_lowercase());
        let cols = columns
            .iter()
            .map(|(k, kind)| {
                let ty = match kind {
                    Kind::Text => "TEXT",
                    Kind::Integer | Kind::Boolean => "INTEGER",
                };
                format!("\"{k}\" {ty}")
            })
            .collect::<Vec<_>>()
            .join(",");
        self.db
            .execute(&format!("CREATE TABLE byo.\"{}\" ({cols})", &name[4..]), [])?;
        Ok(())
    }
    fn plan(&mut self, sql: &str) -> Result<BTreeSet<String>> {
        let (mut stmt, _) = grammar::parse(sql)?;
        let mut aliases = Aliases::default();
        if let ControlFlow::Break(e) = stmt.visit(&mut aliases) {
            return Err(e.into());
        }
        // A global aggregate over no rows still evaluates its projection.
        // Only elide the scan if no nested query could read another source.
        let empty = aliases.queries == 1
            && matches!(&stmt,ast::Statement::Query(q) if q.with.is_none() &&
            matches!(&*q.body,ast::SetExpr::Select(s) if matches!(&s.selection,Some(ast::Expr::Value(v)) if v.value==ast::Value::Boolean(false))));
        if empty
            && let ast::Statement::Query(q) = &mut stmt
            && let ast::SetExpr::Select(s) = &mut *q.body
        {
            // SQLite resolves FALSE to a column of that name if present.
            s.selection = Some(ast::Expr::Value(
                ast::Value::Number("0".into(), false).into(),
            ));
        }
        let sql = stmt.to_string();
        // A same-named physical table in a sibling scope must never be
        // mistaken for a CTE by the database-less read callback.
        aliases.ctes.retain(|alias| {
            !alias.starts_with("sqlite_")
                && !self.registered.get_mut().contains(alias)
                && !TABLES
                    .iter()
                    .chain(KEYS)
                    .any(|(t, _)| t.rsplit('.').next() == Some(alias.as_str()))
        });
        let tables = self.protect(aliases.ctes.clone())?;
        let stmt = self.db.prepare(&sql)?;
        if !stmt.readonly() || stmt.parameter_count() != 0 || stmt.column_count() == 0 {
            return Err("expected a read-only query without parameters".into());
        }
        if stmt.column_names().collect::<BTreeSet<_>>().len() != stmt.column_count() {
            return Err("duplicate output column, use AS to give each a unique name".into());
        }
        self.plans.push_back((sql, aliases.ctes));
        if empty {
            return Ok(BTreeSet::new());
        }
        Ok(tables
            .lock()
            .map_err(|_| "could not inspect source plan")?
            .clone())
    }
    fn explain(&self) -> Result<String> {
        let (sql, _) = self.plans.back().ok_or("missing plan")?;
        let mut stmt = self.db.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
        Ok(stmt
            .query_map([], |r| r.get::<_, String>(3))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .join("\n"))
    }
    fn evaluate(
        &mut self,
        sql: &str,
        plan: &BTreeSet<String>,
        snapshot: &mut Snapshot,
        reads: &Reads,
    ) -> Result<Vec<Value>> {
        if self.plans.is_empty() && &self.plan(sql)? != plan {
            return Err("inconsistent evidence plan".into());
        }
        let (sql, ctes) = self.plans.pop_front().ok_or("missing plan")?;
        let deadline = reads.deadline;
        self.db
            .progress_handler(1000, Some(move || std::time::Instant::now() >= deadline))?;
        self.db
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
        self.insert(plan, snapshot)?;
        self.protect(ctes)?;
        *self.live.lock().map_err(|_| "observations unavailable")? =
            Some((reads.clone(), std::mem::take(&mut snapshot.observations)));
        let result = self.query(&sql);
        let (_, observations) = self
            .live
            .lock()
            .map_err(|_| "observations unavailable")?
            .take()
            .ok_or("missing observations")?;
        snapshot.observations = observations;
        result
    }
}
