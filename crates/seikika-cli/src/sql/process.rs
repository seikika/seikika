//! An explicitly trusted executable can evaluate materialized relations.
//! It cannot extend the plan, request credentials or select itself on replay.
use super::{
    Result, Snapshot,
    backend::{self, Backend},
    external::{self, Kind},
    grammar,
    live::Reads,
    sqlite,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::{Path, PathBuf},
    process::Stdio,
};

pub(super) struct Adapter {
    path: PathBuf,
    validator: sqlite::Database,
    projections: VecDeque<Vec<String>>,
    bytes: usize,
    rows: usize,
}

#[derive(Serialize)]
struct Table<'a> {
    columns: Value,
    rows: &'a [Vec<Value>],
}

#[derive(Serialize)]
struct Request<'a> {
    version: u8,
    query: &'a str,
    projection: &'a [String],
    tables: BTreeMap<&'a str, Table<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    version: u8,
    complete: bool,
    count: usize,
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
}

fn request(
    sql: &str,
    projection: &[String],
    plan: &BTreeSet<String>,
    snapshot: &Snapshot,
) -> Result<Vec<u8>> {
    let schema = backend::schema();
    let mut tables = BTreeMap::new();
    for name in plan {
        let rows = snapshot.tables.get(name).ok_or("missing planned table")?;
        let columns = if let Some(cols) = snapshot.schemas.get(name) {
            json!(cols.keys().collect::<Vec<_>>())
        } else {
            schema[name].clone()
        };
        tables.insert(name.as_str(), Table { columns, rows });
    }
    let input = Request {
        version: 1,
        query: sql,
        projection,
        tables,
    };
    let mut buf = Vec::new();
    serde_json::to_writer(&mut buf, &input)?;
    if buf.len() > 64 * 1024 * 1024 {
        return Err("engine request exceeds 64 MiB".into());
    }
    Ok(buf)
}

impl Adapter {
    pub(super) fn new(path: &Path) -> Result<Self> {
        Ok(Self {
            path: path.to_owned(),
            validator: sqlite::Database::new()?,
            projections: VecDeque::new(),
            rows: 0,
            bytes: 0,
        })
    }

    fn decode(&mut self, bytes: &[u8], projection: &[String]) -> Result<Vec<Value>> {
        let doc: Response = serde_json::from_slice(bytes).map_err(|_| "invalid engine response")?;
        if doc.version != 1
            || !doc.complete
            || doc.count != doc.rows.len()
            || doc.columns != projection
        {
            return Err("engine version, completeness, count or columns differ from plan".into());
        }
        self.rows += doc.count;
        if self.rows > 100000 {
            return Err("too many engine rows".into());
        }
        let mut output = Vec::with_capacity(doc.count);
        for row in doc.rows {
            if row.len() != projection.len() || row.iter().any(|v| v.is_object() || v.is_array()) {
                return Err("expected one scalar per projected column".into());
            }
            let record = Value::Object(
                projection
                    .iter()
                    .cloned()
                    .zip(row.into_iter().map(|v| match v {
                        Value::Bool(b) => json!(i64::from(b)),
                        other => other,
                    }))
                    .collect(),
            );
            self.bytes += record.to_string().len();
            if self.bytes > 32 * 1024 * 1024 {
                return Err("engine result too large".into());
            }
            output.push(record);
        }
        Ok(output)
    }
}

impl Backend for Adapter {
    fn register(&self, name: &str, columns: &BTreeMap<String, Kind>) -> Result<()> {
        self.validator.register(name, columns)
    }
    fn plan(&mut self, sql: &str) -> Result<BTreeSet<String>> {
        let (_, names) = grammar::parse(sql)?;
        let plan = self.validator.plan(sql)?;
        if names.contains("services")
            || plan
                .iter()
                .any(|s| s.starts_with("github.") || s.starts_with("argocd."))
        {
            return Err("process engines require physical tables. Use catalog.entities or an explicit --source".into());
        }
        self.projections.push_back(self.validator.projection()?);
        Ok(plan)
    }
    fn explain(&self) -> Result<String> {
        Ok(format!(
            "Host validation only, adapter not invoked\n{}",
            self.validator.explain()?
        ))
    }
    fn evaluate(
        &mut self,
        sql: &str,
        plan: &BTreeSet<String>,
        snapshot: &mut Snapshot,
        reads: &Reads,
    ) -> Result<Vec<Value>> {
        if self.projections.is_empty() && &self.plan(sql)? != plan {
            return Err("inconsistent evidence plan".into());
        }
        let projection = self.projections.pop_front().ok_or("missing projection")?;
        let bytes = request(sql, &projection, plan, snapshot)?;
        let mut cmd = tokio::process::Command::new(&self.path);
        cmd.env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let out = rt
            .block_on(external::exchange(cmd, Some(&bytes), reads.remaining()?))
            .map_err(|_| "engine command failed, timed out or exceeded its output budget")?;
        self.decode(&out, &projection)
    }
}
