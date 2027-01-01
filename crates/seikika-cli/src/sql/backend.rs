//! The engine owns planning and execution. Sessions own grants and evidence.
use super::{Options, Result, Snapshot, external::Kind, live::Reads, options::Engine};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
pub(super) const TABLES: &[(&str, &str)] = &[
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

pub(super) const SERVICES:&str="SELECT id, CAST(coalesce(json_extract(fields,'title'),json_extract(fields,'name'),id) AS TEXT) AS name,
    CAST(coalesce(json_extract(fields,'$.ownership.owner'),json_extract(fields,'owner')) AS TEXT) AS owner,
    CAST(json_extract(fields,'tier') AS TEXT) AS tier,CAST(json_extract(fields,'lifecycle') AS TEXT) AS lifecycle,
    CAST(coalesce(github_repository,json_extract(fields,'fullName'),json_extract(fields,'repository')) AS TEXT) AS repository,
    CAST(json_extract(fields,'argocdApplication') AS TEXT) AS argocd_application, fields, provenance, snapshot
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

pub(super) trait Backend {
    fn register(&self, name: &str, columns: &BTreeMap<String, Kind>) -> Result<()>;
    fn plan(&mut self, sql: &str) -> Result<BTreeSet<String>>;
    fn explain(&self) -> Result<String>;
    fn evaluate(
        &mut self,
        sql: &str,
        plan: &BTreeSet<String>,
        snapshot: &mut Snapshot,
        reads: &Reads,
    ) -> Result<Vec<Value>>;
}

pub(super) fn open(_snapshot: &Snapshot, o: &Options) -> Result<Box<dyn Backend>> {
    match o.engine {
        Engine::Process => Ok(Box::new(super::process::Adapter::new(
            o.engine_command.as_ref().ok_or("missing engine command")?,
        )?)),
        Engine::Sqlite => Ok(Box::new(super::sqlite::Database::new()?)),
        #[cfg(feature = "datafusion-engine")]
        Engine::Datafusion => Ok(Box::new(super::engine::Database::new(_snapshot)?)),
        #[cfg(not(feature = "datafusion-engine"))]
        Engine::Datafusion => Err("DataFusion is unavailable".into()),
    }
}
