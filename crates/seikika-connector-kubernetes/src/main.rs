//! Read a Kubernetes cluster's workloads and the pods behind them. It only reads.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries `cluster` (this cluster's name in ids and records, required),
//! `url` (its API server, required, https except on this machine), optional `token` or `tokenFile`
//! (a service account's bearer token; the file is read again for each command, as Kubernetes
//! replaces it) or `signIn` (`eks`, `gke` or `aks`: a new token for each command, from the identity
//! the portal runs as), optional `ca` or `caFile` (the cluster's certificate authority, as PEM or base64,
//! then the only one trusted), optional `namespaces` (read only these, with namespaced lists), and
//! optional `workloadUrl` (a workload's page in another tool, with `{namespace}`, `{kind}` and
//! `{name}`). Declare one connector entry per cluster, so that a cluster that is down goes stale
//! on its own.
//!
//! Record kinds:
//! - `kubernetes-workload`: one per Deployment, StatefulSet, DaemonSet, CronJob, and Job, ReplicaSet
//!   or Pod that no other workload controls, `kubernetes:<cluster>/<namespace>/<kind>/<name>`. It
//!   holds the labels, images, replica counts, a `status`, `problems`, the pods, and the services,
//!   ingresses and autoscaler in front of them. Refresh by `external_ids`, or resync in full.
//!
//! The connector lists the resources its role names and nothing else: no Secrets or ConfigMaps.
//! Environment values, commands, annotations and what a container printed are left out of records
//! and messages.
//!
//! It also answers two reads about one workload, whose answers the portal never stores (`live.rs`):
//! `activity`, its containers with what they use and its events, and `logs`, the end of one
//! container's log, which its role allows only if the operator adds it.

mod client;
mod live;
mod model;
mod problems;
mod signin;

use client::{Cluster, Config};
use model::WORKLOAD;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct Kubernetes {
    name: String,
    workload_url: Option<String>,
    cluster: Cluster,
}

impl Kubernetes {
    fn new(mut config: Config) -> Result<Self, String> {
        let name = config.cluster.trim();
        if name.is_empty() || name.len() > 200 || name.chars().any(char::is_control) {
            return Err("cluster must be a name of 1 to 200 characters".into());
        }
        if let Some(url) = &config.workload_url
            && !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return Err("workloadUrl must be an http or https address".into());
        }
        Ok(Kubernetes {
            name: name.to_owned(),
            workload_url: config.workload_url.take(),
            cluster: Cluster::new(config)?,
        })
    }

    fn records(&self, objects: &model::Objects) -> BTreeMap<String, Value> {
        model::workloads(objects, &self.name, self.workload_url.as_deref())
    }

    /// Reads the namespaces the ids are in, so that a refreshed record is worked out exactly as
    /// a resync would.
    async fn refresh(&self, ids: &[Value], out: &mut Out) -> Result<(), String> {
        let mut by_namespace: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for id in ids {
            let id = id.as_str().ok_or("external_ids must be strings")?;
            match model::namespace_of(&self.name, id).filter(|n| self.cluster.reads(n)) {
                Some(namespace) => by_namespace.entry(namespace).or_default().push(id),
                None => out.not_found(WORKLOAD, id),
            }
        }
        for (namespace, ids) in by_namespace {
            match self.cluster.namespace(namespace).await {
                Ok(objects) => {
                    let mut records = self.records(&objects);
                    for id in ids {
                        match records.remove(id) {
                            Some(data) => out.record(WORKLOAD, id, data),
                            None => out.not_found(WORKLOAD, id),
                        }
                    }
                }
                Err(message) => {
                    for id in ids {
                        out.error("source", &message, Some(id));
                    }
                }
            }
        }
        Ok(())
    }

    async fn resync(&self, out: &mut Out) -> Result<(), String> {
        let objects = self.cluster.everything().await?;
        for resource in &objects.unread {
            out.log(
                "warn",
                &format!("the token may not list {resource}, so workloads are shown without them"),
            );
        }
        for (id, data) in self.records(&objects) {
            out.record(WORKLOAD, &id, data);
        }
        out.snapshot_complete(WORKLOAD);
        Ok(())
    }
}

impl Source for Kubernetes {
    fn name(&self) -> &str {
        "kubernetes"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        json!({"refresh": {WORKLOAD: ["external_ids"]}, "resync": [WORKLOAD],
               "reads": {WORKLOAD: live::READS}})
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match command["command"].as_str() {
            Some("refresh") if command["kind"] == WORKLOAD => {
                let ids = command["external_ids"]
                    .as_array()
                    .ok_or("only external_ids refreshes are supported")?;
                self.refresh(ids, out).await
            }
            Some("resync") => {
                let kinds = command["kinds"].as_array().ok_or("kinds required")?;
                if kinds.iter().any(|k| k != WORKLOAD) {
                    return Err(format!("only {WORKLOAD} can be resynced"));
                }
                self.resync(out).await
            }
            Some("read") if command["kind"] == WORKLOAD => {
                live::read(&self.cluster, &self.name, command, out).await
            }
            _ => Err("unsupported command or kind".into()),
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str::<Config>(&config)
        .map_err(|e| {
            // Field errors name the field; type errors can quote a value, such as a token.
            let said = e.to_string();
            if said.starts_with("unknown field") || said.starts_with("missing field") {
                format!("invalid SEIKIKA_CONNECTOR_CONFIG for Kubernetes: {said}")
            } else {
                format!(
                    "invalid SEIKIKA_CONNECTOR_CONFIG for Kubernetes at line {} column {}",
                    e.line(),
                    e.column()
                )
            }
        })
        .and_then(Kubernetes::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-kubernetes: {error}");
            std::process::exit(2);
        }
    }
}
