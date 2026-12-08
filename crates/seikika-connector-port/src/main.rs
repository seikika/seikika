//! Port catalog ingestion and delegated self-service actions over Seikika's stdio protocol.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries the installation name and Port machine credentials.
//! It can also select blueprints, enable workflow discovery, and bind actions to an upstream
//! identifier. Installations with action bindings need a persistent run journal.

mod catalog;
mod client;
mod delegate;
mod publish;

use catalog::{ACTION, BLUEPRINT, CATALOG, ENTITY, RUN, SCORECARD};
use client::{Failure, PortApi, base_url};
use delegate::{Binding, Delegation, Remote};
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    installation: String,
    url: Option<String>,
    client_id: String,
    client_secret: String,
    ui_url: Option<String>,
    #[serde(default)]
    blueprints: BTreeSet<String>,
    #[serde(default)]
    allow_empty: bool,
    #[serde(default)]
    include_workflows: bool,
    #[serde(default)]
    actions: BTreeMap<String, Binding>,
    journal_dir: Option<PathBuf>,
}

struct Port {
    installation: String,
    api: PortApi,
    selected: BTreeSet<String>,
    allow_empty: bool,
    include_workflows: bool,
    delegation: Delegation,
}

impl Port {
    fn new(config: Config) -> Result<Self, String> {
        let installation = config.installation;
        if installation.is_empty()
            || installation.len() > 63
            || !installation
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || config.blueprints.iter().any(|b| !catalog::segment(b))
        {
            return Err("Port installation must be a lowercase slug and blueprints must be valid identifiers".into());
        }
        let api = PortApi::new(
            config.url.as_deref().unwrap_or("https://api.port.io"),
            &config.client_id,
            &config.client_secret,
        )?;
        let ui = config.ui_url.as_deref().map(base_url).transpose()?;
        let delegation =
            Delegation::new(installation.clone(), config.actions, config.journal_dir, ui)?;
        Ok(Self {
            installation,
            api,
            selected: config.blueprints,
            allow_empty: config.allow_empty,
            include_workflows: config.include_workflows,
            delegation,
        })
    }

    async fn resync(&mut self, kinds: &[Value], out: &mut Out) -> Result<(), Failure> {
        if kinds
            .iter()
            .any(|k| !k.as_str().is_some_and(|k| CATALOG.contains(&k)))
        {
            return Err("unsupported Port resync record kind".into());
        }
        let records = self.catalog(kinds).await?;
        self.emit(kinds, records, out);
        Ok(())
    }

    async fn catalog(
        &mut self,
        kinds: &[Value],
    ) -> Result<BTreeMap<(&'static str, String), Value>, Failure> {
        let mut records = BTreeMap::new();
        let reads_blueprints = kinds
            .iter()
            .any(|k| k == BLUEPRINT || k == ENTITY || k == SCORECARD);
        if reads_blueprints {
            let blueprints = catalog::blueprints(&mut self.api, &self.selected).await?;
            if blueprints.is_empty() && !self.allow_empty {
                return Err("Port returned an empty blueprint list; check account visibility or set allowEmpty".into());
            }
            for (id, blueprint) in blueprints {
                if kinds.iter().any(|k| k == BLUEPRINT) {
                    self.collect(&mut records, BLUEPRINT, None, blueprint.clone())?;
                }
                if kinds.iter().any(|k| k == ENTITY) {
                    for item in catalog::entities(&mut self.api, &id).await? {
                        let (external, record) = self.entity_record(&id, &blueprint, item)?;
                        if records.insert((ENTITY, external), record).is_some() {
                            return Err("Port returned a duplicate source identity".into());
                        }
                    }
                }
                if kinds.iter().any(|k| k == SCORECARD) {
                    for item in catalog::scorecards(&mut self.api, &id).await? {
                        self.collect(&mut records, SCORECARD, Some(&id), item)?;
                    }
                }
            }
        }
        if kinds.iter().any(|k| k == ACTION) {
            for item in catalog::actions(&mut self.api).await? {
                self.collect(&mut records, ACTION, None, item)?;
            }
        }
        if self.include_workflows && kinds.iter().any(|k| k == ACTION) {
            for item in catalog::workflows(&mut self.api).await? {
                self.collect(&mut records, ACTION, Some("workflow"), item)?;
            }
        }
        // The host refuses oversized NDJSON frames. Check before emitting any completion marker
        // so a valid but unusually large Port object cannot cause a partially ingested snapshot.
        if records.values().any(|data| {
            data.to_string().len() > seikika_connect::core::stdio::MAX_FRAME_BYTES - 32_768
        }) {
            return Err("a Port record exceeds the Seikika connector frame limit".into());
        }
        Ok(records)
    }

    fn emit(
        &self,
        kinds: &[Value],
        records: BTreeMap<(&'static str, String), Value>,
        out: &mut Out,
    ) {
        // Commit a complete read only after every requested list and record has been validated.
        let count = records.len();
        for ((kind, id), record) in records {
            out.record(kind, &id, record);
        }
        out.progress(count as u64, Some(count as u64), "records");
        for kind in kinds
            .iter()
            .filter_map(Value::as_str)
            .collect::<BTreeSet<_>>()
        {
            out.snapshot_complete(kind);
        }
        out.log(
            "info",
            &format!(
                "Port {} catalog read completed with {count} records",
                self.installation
            ),
        );
    }

    fn collect(
        &self,
        records: &mut BTreeMap<(&'static str, String), Value>,
        kind: &'static str,
        scope: Option<&str>,
        item: Value,
    ) -> Result<(), Failure> {
        let (id, record) = catalog::record(&self.installation, scope, item)?;
        if records.insert((kind, id), record).is_some() {
            return Err("Port returned a duplicate source identity".into());
        }
        Ok(())
    }

    fn entity_record(
        &self,
        blueprint_id: &str,
        blueprint: &Value,
        item: Value,
    ) -> Result<(String, Value), Failure> {
        let links = catalog::links(&self.installation, blueprint, &item);
        let (id, mut data) = catalog::record(&self.installation, Some(blueprint_id), item)?;
        data["links"] = json!(links);
        Ok((id, data))
    }

    async fn refresh_entity(&mut self, blueprint: &str, id: &str) -> Result<Value, Failure> {
        let item = catalog::entity(&mut self.api, blueprint, id).await?;
        let schema = if item["relations"].as_object().is_some_and(|r| !r.is_empty()) {
            catalog::blueprint(&mut self.api, blueprint)
                .await
                .map_err(|mut error| {
                    // A missing blueprint read is not an authoritative 404 about this entity.
                    error.not_found = false;
                    error
                })?
        } else {
            Value::Null
        };
        self.entity_record(blueprint, &schema, item)
            .map(|(_, data)| data)
    }

    async fn refresh(&mut self, kind: &str, ids: &[Value], out: &mut Out) -> Result<(), String> {
        for id in ids {
            let id = id.as_str().ok_or("external_ids must be strings")?;
            let Some((installation, rest)) =
                id.strip_prefix("port:").and_then(|id| id.split_once('/'))
            else {
                out.not_found(kind, id);
                continue;
            };
            if installation != self.installation {
                out.error(
                    "source",
                    "external ID belongs to a different Port installation",
                    Some(id),
                );
                continue;
            }
            let result = match kind {
                ENTITY => {
                    if let Some((blueprint, entity)) = rest
                        .split_once('/')
                        .and_then(|(b, e)| Some((catalog::unkey(b)?, catalog::unkey(e)?)))
                        .filter(|(b, _)| self.selected.is_empty() || self.selected.contains(b))
                    {
                        self.refresh_entity(&blueprint, &entity).await
                    } else {
                        Err("invalid or out-of-scope Port entity ID".into())
                    }
                }
                RUN => {
                    let (remote, rest) = rest
                        .strip_prefix("workflow/")
                        .map_or((Remote::Action, rest), |id| (Remote::Workflow, id));
                    if let Some(run) = catalog::unkey(rest) {
                        self.delegation
                            .fetch_run(&mut self.api, remote, &run)
                            .await
                            .and_then(|v| delegate::run_record(remote, &v))
                    } else {
                        Err("invalid Port run ID".into())
                    }
                }
                _ => {
                    return Err("only port-entity and port-run support external_ids refresh".into());
                }
            };
            match result {
                Ok(data) => out.record(kind, id, data),
                Err(e) if e.not_found => out.not_found(kind, id),
                Err(e) => {
                    if let Some(secs) = e.retry_after {
                        out.retry_after(secs);
                    }
                    out.error("source", &e.message, Some(id));
                }
            }
        }
        Ok(())
    }
}

impl Source for Port {
    fn name(&self) -> &str {
        &self.installation
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        json!({"resync": CATALOG, "refresh": {ENTITY: ["external_ids"], RUN: ["external_ids"]},
               "actions": self.delegation.capabilities()})
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match command["command"].as_str() {
            Some("resync") => self
                .resync(command["kinds"].as_array().ok_or("kinds required")?, out)
                .await
                .map_err(|e| {
                    if let Some(secs) = e.retry_after {
                        out.retry_after(secs);
                    }
                    format!("Port {}: {}", self.installation, e.message)
                }),
            Some("refresh") => {
                self.refresh(
                    command["kind"].as_str().ok_or("kind required")?,
                    command["external_ids"]
                        .as_array()
                        .ok_or("external_ids required")?,
                    out,
                )
                .await
            }
            Some("preview") => {
                self.delegation.preview(&mut self.api, command, out).await;
                Ok(())
            }
            Some("run") => self.delegation.run(&mut self.api, command, out).await,
            _ => Err("unsupported Port command".into()),
        }
    }
}

async fn serve() -> Result<(), String> {
    let raw = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_default();
    let mut config: Config =
        serde_json::from_str(&raw).map_err(|_| "invalid Port connector configuration")?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        // Standalone read/export modes neither start nor delegate actions.
        config.actions.clear();
    }
    let mut source = Port::new(config)?;
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => run_stdio(source).await,
        ["capture", kinds @ ..] => {
            let kinds = if kinds.is_empty() {
                CATALOG.iter().map(|k| json!(k)).collect::<Vec<_>>()
            } else {
                kinds.iter().map(|k| json!(k)).collect()
            };
            if kinds
                .iter()
                .any(|k| !k.as_str().is_some_and(|k| CATALOG.contains(&k)))
            {
                return Err("capture accepts only Port catalog record kinds".into());
            }
            let records = source.catalog(&kinds).await.map_err(|e| e.message)?;
            for ((kind, id), record) in records {
                println!(
                    "{}",
                    json!({"type": "record", "kind": kind, "externalId": id, "data": record})
                );
            }
        }
        ["capture-run", id] | ["capture-run", id, "--workflow"] => {
            if !catalog::segment(id) {
                return Err("invalid Port action run ID".into());
            }
            let (remote, prefix) = if args.last().is_some_and(|s| s == "--workflow") {
                (Remote::Workflow, "workflow/")
            } else {
                (Remote::Action, "")
            };
            let item = source.delegation.fetch_run(&mut source.api, remote, id).await.map_err(|e| e.message)?;
            let value = delegate::run_record(remote, &item).map_err(|e| e.message)?;
            let external = format!("port:{}/{prefix}{}", source.installation, catalog::key(id));
            println!("{}", json!({"type":"record", "kind":RUN, "externalId":external, "data":value}));
        }
        ["publish-scores", input] | ["publish-scores", input, "--apply"] => {
            let applying = args.last().is_some_and(|s| s == "--apply");
            let file = std::fs::File::open(input).map_err(|_| "could not open Seikika report")?;
            let report: Value = serde_json::from_reader(std::io::BufReader::new(file))
                .map_err(|_| "invalid Seikika report")?;
            let rows = publish::prepare(&report, &source.installation, applying)?;
            if applying {
                publish::apply(&mut source.api, &rows).await?;
                eprintln!(
                    "Published {} assessment rows to Port {}",
                    rows.len(),
                    source.installation
                );
            } else {
                println!("{}", json!(rows));
            }
        }
        _ => return Err(
            "usage: seikika-connector-port [capture [KIND ...] | capture-run ID [--workflow] | publish-scores REPORT [--apply]]"
                .into(),
        ),
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = serve().await {
        eprintln!("seikika-connector-port: {error}");
        std::process::exit(2);
    }
}
