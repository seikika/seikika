//! A dataset pins files, never commands. The operator authenticates the root
//! digest and approves the whole closure, including every child and review.
mod io;
mod profiles;
mod read;
pub(super) mod remote;
mod trust;
mod wire;
mod write;

use super::{Node, Options, Reader, Ready, codec, validate_records};
use crate::report::portable;
pub(super) fn strict(bytes: &[u8]) -> Result<serde_json::Value, String> {
    io::strict(bytes)
}
pub(super) fn read_records(source: &str, bytes: &[u8]) -> Result<Vec<Record>, String> {
    profiles::read_records(source, bytes)
}
pub(super) fn records(rows: &[&Record]) -> Result<Vec<u8>, String> {
    profiles::records(rows)
}
pub(super) use read::Incoming;
use seikika_connect::hub::now;
use seikika_store::{InputSnapshot, Record};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use wire::{Identity, State};

#[derive(clap::Args)]
pub(crate) struct Export {
    /// Export a portable dataset to a new private directory. Includes restricted fields.
    #[arg(long, value_name="DIR",group="input_capture",requires_all=["input_state","dataset_issuer","dataset_scope","dataset_id"],conflicts_with_all=["observations","input_replay"])]
    export_dataset: Option<PathBuf>,
    /// Stable producer name for this export.
    #[arg(long, requires = "export_dataset")]
    dataset_issuer: Option<String>,
    /// Operator-defined scope for this export.
    #[arg(long, requires = "export_dataset")]
    dataset_scope: Option<String>,
    /// Unique immutable export ID within this issuer and scope.
    #[arg(long, requires = "export_dataset")]
    dataset_id: Option<String>,
    /// Trusted local plan outside the dataset. Import or export only its pinned v1 observations.
    #[arg(long,value_name="FILE",conflicts_with_all=["fixtures","tree","observations","capture_inputs","replay_inputs"])]
    pub(super) dataset_plan: Option<PathBuf>,
}

impl Export {
    pub(crate) fn requested(&self) -> bool {
        self.export_dataset.is_some() || self.dataset_plan.is_some()
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.export_dataset.iter().chain(&self.dataset_plan)
    }

    pub(super) fn validate(&self, o: &Options) -> Result<(), String> {
        if let Some(plan) = &self.dataset_plan {
            let dir = self
                .export_dataset
                .as_ref()
                .or(o.reader.dataset.as_ref())
                .ok_or("use --dataset-plan with --dataset or --export-dataset")?;
            if dir.exists()
                && plan
                    .canonicalize()
                    .map_err(|e| e.to_string())?
                    .starts_with(dir.canonicalize().map_err(|e| e.to_string())?)
            {
                return Err("keep the trusted observation plan outside the dataset".into());
            }
        }
        Ok(())
    }

    fn identity(&self, state: &str) -> Result<Identity, String> {
        let id = Identity {
            id: self.dataset_id.clone().ok_or("missing dataset ID")?,
            scope: self.dataset_scope.clone().ok_or("missing dataset scope")?,
            issuer: self
                .dataset_issuer
                .clone()
                .ok_or("missing dataset issuer")?,
            created_at: now(),
            state: State::new(state)?,
        };
        id.check()?;
        Ok(id)
    }
}

pub(super) fn prepare(o: &Options, nodes: &[Node]) -> Result<Vec<Ready>, String> {
    let (ready, sha, outcome) = if let Some(dir) = &o.reader.dataset {
        let incoming = Incoming::open(dir, &o.reader)?;
        if incoming.tree() != o.tree {
            return Err("dataset tree selection differs".into());
        }
        let ready = incoming.admit(o, nodes)?;
        (
            ready,
            o.reader
                .digest()
                .ok_or("missing dataset digest")?
                .to_owned(),
            "reused",
        )
    } else {
        let dir = o
            .export
            .export_dataset
            .as_ref()
            .ok_or("missing dataset destination")?;
        let id = o.export.identity(o.reader.state()?)?;
        let (ready, sha) = write::export(o, nodes, dir, id)?;
        (ready, sha, "exported")
    };
    eprintln!(
        "{}",
        json!({"event":"dataset","outcome":outcome,"sha256":sha,"portals":nodes.len()})
    );
    Ok(ready)
}

fn roster<'a>(node: &'a Node, skip: &[String]) -> impl Iterator<Item = &'a str> {
    node.manifest
        .connectors
        .iter()
        .filter(move |c| !skip.contains(&c.name))
        .map(|c| c.name.as_str())
}

fn sort_records(rows: &mut [Record]) {
    rows.sort_by(|a, b| {
        (&a.connector, &a.kind, &a.external_id).cmp(&(&b.connector, &b.kind, &b.external_id))
    });
}

// An independent producer can supply only user connectors. In particular,
// generated federation sources are not all marked reserved.
fn standalone(o: &Options, node: &Node, mut records: Vec<Record>) -> Result<Vec<Ready>, String> {
    let m = &node.manifest;
    if o.fixtures
        || o.tree
        || m.connectors.iter().any(|c| {
            !o.skip.contains(&c.name)
                && (c.reserved
                    || matches!(
                        c.package.as_str(),
                        "builtin:federation" | "builtin:workspace"
                    )
                    || (o.export.dataset_plan.is_none() && c.package.starts_with("builtin:")))
        })
    {
        return Err(
            "independent datasets require only user connectors, explicitly skip built-ins".into(),
        );
    }
    sort_records(&mut records);
    let inputs = InputSnapshot {
        records,
        ..Default::default()
    };
    codec::check(&inputs)?;
    validate_records(m, &inputs, &o.skip)?;
    let publications = seikika_api::report::ReportPublications::from_frozen_public(
        &node.loaded.root,
        m,
        &json!({}),
    )?;
    Ok(vec![Ready {
        inputs,
        publications,
        assessments: json!(null),
    }])
}

fn observations(
    o: &Options,
    node: &Node,
    id: &Identity,
    plan: &Path,
    parts: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<Ready>, String> {
    let records = portable::dataset_records(
        plan,
        &node.manifest,
        &o.skip,
        o.reader.state()?,
        &id.scope,
        &id.issuer,
        parts,
    )?;
    standalone(o, node, records)
}
