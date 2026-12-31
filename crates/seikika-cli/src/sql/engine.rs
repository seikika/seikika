//! Query-scoped DataFusion catalog. Bind the input snapshot only after the
//! logical plan passes validation. Each scan converts just its projected fields.
use super::{
    Result, Snapshot, Tables,
    external::{self, Kind},
    live::Reads,
    planner,
};
use datafusion::{
    arrow::{
        array::{ArrayRef, BooleanArray, Int64Array, StringBuilder},
        datatypes::{DataType, Field, Schema, SchemaRef},
        record_batch::{RecordBatch, RecordBatchOptions},
    },
    catalog::{MemorySchemaProvider, Session, TableProvider},
    common::{DataFusionError, Result as DfResult, ScalarValue, tree_node::TreeNodeRecursion},
    datasource::MemTable,
    execution::disk_manager::{DiskManager, DiskManagerMode},
    execution::runtime_env::RuntimeEnvBuilder,
    execution::{SessionStateBuilder, SessionStateDefaults},
    functions::{core, math, string, unicode},
    functions_aggregate as aggregate, functions_window as window,
    logical_expr::{Expr, LogicalPlan, TableType},
    physical_plan::{ExecutionPlan, execute_stream},
    prelude::{SessionConfig, SessionContext},
};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{Arc, Mutex, OnceLock},
};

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
    ("federation.entities", "portal snapshot id kind fields"),
    (
        "federation.assessments",
        "portal snapshot standard subject level failing",
    ),
    ("federation.levels", "portal snapshot standard level total"),
    (
        "federation.panels",
        "portal subject panel live title status url sources",
    ),
    ("github.repositories", "full_name default_branch archived"),
    (
        "github.branch_protection",
        "full_name required_approvals requires_reviews",
    ),
    ("argocd.applications", "name health_status sync_status"),
];

const SERVICES:&str="SELECT id, coalesce(json_extract(fields,'title'),json_extract(fields,'name'),id) AS name,
    coalesce(json_extract(fields,'$.ownership.owner'),json_extract(fields,'owner')) AS owner,
    json_extract(fields,'tier') AS tier,json_extract(fields,'lifecycle') AS lifecycle,
    coalesce(github_repository,json_extract(fields,'fullName'),json_extract(fields,'repository')) AS repository,
    json_extract(fields,'argocdApplication') AS argocd_application, fields, provenance, snapshot
    FROM catalog.entities WHERE kind IN ('Repository','Service','Component')";

pub(super) fn schema() -> Value {
    let mut schema = json!({});
    for (name, cols) in TABLES {
        schema[*name] = json!(cols.split_whitespace().collect::<Vec<_>>());
    }
    schema["catalog.services"] = json!([
        "id",
        "name",
        "owner",
        "tier",
        "lifecycle",
        "repository",
        "argocd_application",
        "fields",
        "provenance",
        "snapshot"
    ]);
    schema
}

// The wire names also identify v1 captures made by the SQLite CLI.
fn physical(name: &str) -> &str {
    match name {
        "github.repositories" | "github.branch_protection" => "github.repo_keys",
        "argocd.applications" => "argocd.app_keys",
        "catalog.services" => "catalog.entities",
        _ => name,
    }
}

// Ordinary checkout scans build Arrow buffers directly. Captures use the
// original v1 row format and materialize the column on the first full scan.
pub(super) type Paths = Arc<OnceLock<Vec<RecordBatch>>>;

pub(super) fn bind_paths(paths: &Paths, files: &str) -> Result<()> {
    let schema = Arc::new(Schema::new(vec![field("workspace.files", "path")]));
    let mut batches = Vec::new();
    let mut builder = StringBuilder::new();
    let mut count = 0;
    for path in files.split_terminator('\0') {
        builder.append_value(path);
        count += 1;
        if count == 8192 {
            batches.push(RecordBatch::try_new(
                schema.clone(),
                vec![Arc::new(builder.finish())],
            )?);
            count = 0;
        }
    }
    if count != 0 {
        batches.push(RecordBatch::try_new(
            schema,
            vec![Arc::new(builder.finish())],
        )?);
    }
    paths
        .set(batches)
        .map_err(|_| "checkout already bound".into())
}

#[derive(Debug)]
struct Source {
    name: String,
    schema: SchemaRef,
    tables: Arc<Mutex<Tables>>,
    // This provider lives only for one immutable snapshot. Full path scans
    // recur in self joins and batches. Share the Arrow buffers in that case.
    paths: Paths,
}

fn field(name: &str, column: &str) -> Field {
    let ty = match (name, column) {
        ("evidence.observations", "cached" | "observed_at")
        | ("federation.levels", "total")
        | ("federation.panels", "live")
        | ("github.repositories", "archived")
        | ("github.branch_protection", "required_approvals" | "requires_reviews") => {
            DataType::Int64
        }
        _ => DataType::Utf8,
    };
    let mut field = Field::new(column, ty, true);
    if name != physical(name) && !matches!(column, "name" | "full_name") {
        field = field.with_metadata([("seikika.source".to_owned(), name.to_owned())]);
    }
    field
}

fn column(rows: &[Vec<Value>], index: usize, field: &Field) -> DfResult<ArrayRef> {
    if field.metadata().contains_key("seikika.source") {
        return Err(DataFusionError::Plan(format!(
            "unresolved live field {}",
            field.name()
        )));
    }
    let cells = rows.iter().map(|row| {
        row.get(index)
            .ok_or_else(|| DataFusionError::Execution("short captured row".into()))
    });
    if field.data_type() == &DataType::Boolean {
        let mut array = BooleanArray::builder(rows.len());
        for cell in cells {
            match cell? {
                Value::Null => array.append_null(),
                Value::Bool(v) => array.append_value(*v),
                _ => return Err(DataFusionError::Execution("invalid boolean".into())),
            }
        }
        return Ok(Arc::new(array.finish()));
    }
    if field.data_type() == &DataType::Int64 {
        let mut array = Int64Array::builder(rows.len());
        for cell in cells {
            match cell? {
                Value::Null => array.append_null(),
                Value::Bool(v) => array.append_value(i64::from(*v)),
                v => array.append_value(
                    v.as_i64()
                        .ok_or_else(|| DataFusionError::Execution("invalid integer".into()))?,
                ),
            }
        }
        return Ok(Arc::new(array.finish()));
    }
    let mut array = StringBuilder::new();
    for cell in cells {
        match cell? {
            Value::Null => array.append_null(),
            Value::String(v) => array.append_value(v),
            v => array.append_value(v.to_string()),
        }
    }
    Ok(Arc::new(array.finish()))
}

#[async_trait::async_trait]
impl TableProvider for Source {
    fn schema(&self) -> SchemaRef {
        self.schema.clone()
    }
    fn table_type(&self) -> TableType {
        TableType::Base
    }
    async fn scan(
        &self,
        state: &dyn Session,
        projection: Option<&[usize]>,
        filters: &[Expr],
        limit: Option<usize>,
    ) -> DfResult<Arc<dyn ExecutionPlan>> {
        if self.name == "workspace.files"
            && let Some(batches) = self.paths.get()
        {
            return MemTable::try_new(self.schema(), vec![batches.clone()])?
                .scan(state, projection, filters, limit)
                .await;
        }
        let indices = projection.map_or_else(
            || (0..self.schema.fields().len()).collect::<Vec<_>>(),
            |v| v.to_vec(),
        );
        let schema = Arc::new(self.schema.project(&indices)?);
        let shared = self.name == "workspace.files" && indices == [0] && limit.is_none();
        let batches = {
            let tables = self
                .tables
                .lock()
                .map_err(|_| DataFusionError::Execution("snapshot unavailable".into()))?;
            let rows = tables.get(physical(&self.name)).ok_or_else(|| {
                DataFusionError::Execution(format!("{} absent from snapshot", self.name))
            })?;
            let mut batches = vec![];
            for chunk in rows[..rows.len().min(limit.unwrap_or(usize::MAX))].chunks(8192) {
                let cols = indices
                    .iter()
                    .map(|&i| column(chunk, i, self.schema.field(i)))
                    .collect::<DfResult<Vec<_>>>()?;
                let options = RecordBatchOptions::new().with_row_count(Some(chunk.len()));
                batches.push(RecordBatch::try_new_with_options(
                    schema.clone(),
                    cols,
                    &options,
                )?);
            }
            if shared {
                let _ = self.paths.set(batches.clone());
            }
            batches
        };
        MemTable::try_new(schema, vec![batches])?
            .scan(state, None, filters, limit)
            .await
    }
}

pub(super) struct Database {
    pub(super) rt: tokio::runtime::Runtime,
    ctx: SessionContext,
    tables: Arc<Mutex<Tables>>,
    paths: Paths,
    live: planner::Lookups,
    plans: VecDeque<LogicalPlan>,
    output_bytes: usize,
    output_rows: usize,
}

impl Database {
    pub(super) fn new(snapshot: &Snapshot) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        // Each source supplies one partition. Repartitioning these bounded
        // inputs adds exchange buffers and tasks to every small join.
        let config = SessionConfig::new().with_target_partitions(1);
        let env = RuntimeEnvBuilder::new()
            .with_disk_manager_builder(DiskManager::builder().with_mode(DiskManagerMode::Disabled))
            .with_memory_limit(256 * 1024 * 1024, 1.0)
            .build_arc()?;
        // Omit file formats, table factories and functions outside the
        // read grammar. Keep DataFusion's expression and physical planners.
        let state = SessionStateBuilder::new()
            .with_config(config)
            .with_runtime_env(env)
            .with_expr_planners(SessionStateDefaults::default_expr_planners())
            .with_scalar_functions(vec![
                core::coalesce(),
                core::nullif(),
                math::abs(),
                math::round(),
                string::lower(),
                string::upper(),
                string::concat(),
                string::btrim(),
                string::ltrim(),
                string::rtrim(),
                string::replace(),
                unicode::character_length(),
                unicode::strpos(),
                unicode::substr(),
            ])
            .with_aggregate_functions(vec![
                aggregate::count::count_udaf(),
                aggregate::sum::sum_udaf(),
                aggregate::average::avg_udaf(),
                aggregate::min_max::min_udaf(),
                aggregate::min_max::max_udaf(),
                aggregate::string_agg::string_agg_udaf(),
            ])
            .with_window_functions(vec![
                window::row_number::row_number_udwf(),
                window::rank::rank_udwf(),
            ])
            .build();
        let ctx = SessionContext::new_with_state(state);
        planner::register_json(&ctx);
        Ok(Self {
            rt,
            ctx,
            tables: Arc::default(),
            paths: snapshot.paths.clone(),
            live: Default::default(),
            plans: VecDeque::new(),
            output_bytes: 0,
            output_rows: 0,
        })
    }

    fn register_inputs(&self, relations: &BTreeSet<String>) -> Result<()> {
        if relations.is_empty() {
            return Ok(());
        }
        let ctx = &self.ctx;
        let catalog = ctx.catalog("datafusion").ok_or("missing catalog")?;
        for &(name, cols) in TABLES {
            let (namespace, table) = name.split_once('.').ok_or("missing schema")?;
            let needed = relations.contains(table)
                || (name == "catalog.entities" && relations.contains("services"));
            if !needed {
                continue;
            }
            if catalog.schema(namespace).is_none() {
                catalog.register_schema(namespace, Arc::new(MemorySchemaProvider::new()))?;
            }
            if ctx.table_exist(name)? {
                continue;
            }
            let fields = cols
                .split_whitespace()
                .map(|c| field(name, c))
                .collect::<Vec<_>>();
            let provider = Source {
                name: name.into(),
                schema: Arc::new(Schema::new(fields)),
                tables: Arc::clone(&self.tables),
                paths: self.paths.clone(),
            };
            ctx.register_table(name, Arc::new(provider))?;
        }
        Ok(())
    }

    pub(super) fn register(&self, name: &str, columns: &BTreeMap<String, Kind>) -> Result<()> {
        external::validate(name, columns)?;
        let catalog = self.ctx.catalog("datafusion").ok_or("missing catalog")?;
        if catalog.schema("byo").is_none() {
            catalog.register_schema("byo", Arc::new(MemorySchemaProvider::new()))?;
        }
        let fields = columns
            .iter()
            .map(|(column, kind)| {
                let ty = match kind {
                    Kind::Text => DataType::Utf8,
                    Kind::Integer => DataType::Int64,
                    Kind::Boolean => DataType::Boolean,
                };
                Field::new(column, ty, true)
            })
            .collect::<Vec<_>>();
        let provider = Source {
            name: name.to_owned(),
            schema: Arc::new(Schema::new(fields)),
            tables: self.tables.clone(),
            paths: Paths::default(),
        };
        self.ctx.register_table(name, Arc::new(provider))?;
        Ok(())
    }

    pub(super) fn plan(&mut self, sql: &str) -> Result<BTreeSet<String>> {
        let (statement, relations) = planner::parse(sql)?;
        self.register_inputs(&relations)?;
        if relations.contains("services") && !self.ctx.table_exist("catalog.services")? {
            let view = self.rt.block_on(self.ctx.sql(SERVICES))?;
            self.ctx
                .register_table("catalog.services", view.into_view())?;
        }
        let state = self.ctx.state();
        let plan = self.rt.block_on(state.statement_to_plan(statement))?;
        if plan.schema().fields().len() > 128
            || plan
                .schema()
                .fields()
                .iter()
                .map(|f| f.name())
                .collect::<BTreeSet<_>>()
                .len()
                != plan.schema().fields().len()
        {
            return Err("use at most 128 distinct output column names".into());
        }
        let plan = planner::hydrate(plan, &self.live)?;
        let plan = state.optimize(&plan)?;
        let mut tables = BTreeSet::new();
        plan.apply_with_subqueries(|node| {
            if let LogicalPlan::TableScan(scan) = node {
                let name = scan.table_name.to_string();
                tables
                    .insert(physical(name.strip_prefix("datafusion.").unwrap_or(&name)).to_owned());
            }
            Ok(TreeNodeRecursion::Continue)
        })?;
        self.plans.push_back(plan);
        Ok(tables)
    }

    pub(super) fn explain(&self) -> Result<String> {
        Ok(self
            .plans
            .back()
            .ok_or("missing plan")?
            .display_indent()
            .to_string())
    }

    pub(super) fn evaluate(
        &mut self,
        sql: &str,
        plan: &BTreeSet<String>,
        snapshot: &mut Snapshot,
        reads: &Reads,
    ) -> Result<Vec<Value>> {
        if self.plans.is_empty() && &self.plan(sql)? != plan {
            return Err("inconsistent evidence plan".into());
        }
        for name in plan {
            if !snapshot.tables.contains_key(name) {
                return Err(format!("{name} is absent from this snapshot").into());
            }
        }
        let logical = self.plans.pop_front().ok_or("missing plan")?;
        let state = self.ctx.state();
        let remaining = reads.remaining()?;
        *self.tables.lock().map_err(|_| "snapshot unavailable")? =
            std::mem::take(&mut snapshot.tables);
        *self.live.lock().map_err(|_| "observations unavailable")? =
            Some((reads.clone(), std::mem::take(&mut snapshot.observations)));
        let result = self.rt.block_on(async {
            tokio::time::timeout(remaining, async {
                // SessionState::create_physical_plan would run the logical
                // optimizer again after the source grant has been decided.
                let physical = state
                    .query_planner()
                    .create_physical_plan(&logical, &state)
                    .await?;
                let stream = execute_stream(physical, state.task_ctx())?;
                output(stream, &mut self.output_bytes, &mut self.output_rows).await
            })
            .await
        });
        snapshot.tables =
            std::mem::take(&mut *self.tables.lock().map_err(|_| "snapshot unavailable")?);
        let (_, observations) = self
            .live
            .lock()
            .map_err(|_| "observations unavailable")?
            .take()
            .ok_or("missing observations")?;
        snapshot.observations = observations;
        result?
    }
}

async fn output(
    mut stream: datafusion::physical_plan::SendableRecordBatchStream,
    bytes: &mut usize,
    count: &mut usize,
) -> Result<Vec<Value>> {
    let mut rows = vec![];
    while let Some(batch) = stream.next().await {
        let batch = batch?;
        for i in 0..batch.num_rows() {
            let mut row = json!({});
            for (field, array) in batch.schema().fields().iter().zip(batch.columns()) {
                let cell = ScalarValue::try_from_array(array, i)?;
                row[field.name()] = match cell {
                    v if v.is_null() => Value::Null,
                    ScalarValue::Boolean(Some(b)) => json!(i64::from(b)),
                    ScalarValue::Utf8(Some(v))
                    | ScalarValue::Utf8View(Some(v))
                    | ScalarValue::LargeUtf8(Some(v)) => Value::String(v),
                    v => serde_json::from_str(&v.to_string())
                        .map_err(|_| "expected finite numbers or UTF-8 text")?,
                };
            }
            *bytes += row.to_string().len();
            *count += 1;
            if *count > 100000 || *bytes > 32 * 1024 * 1024 {
                return Err("result too large, narrow the query".into());
            }
            rows.push(row);
        }
    }
    Ok(rows)
}
