//! Controller-authored inventory. A source never sets its own freshness policy.
use super::{Node, Options, dataset};
use seikika_store::Record;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, serde::Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Policy {
    Live,
    PreferExisting,
    RequireExisting,
    ObserveOnly,
    Refresh,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    policy: Policy,
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::report::bundle) struct Source {
    pub component: String,
    pub connector: String,
    pub(super) policy: Option<Policy>,
    pub procedure: Option<String>,
    pub max_age_seconds: Option<u64>,
    pub expected: Option<BTreeMap<String, Vec<String>>>,
    pub sha256: Option<String>,
}

pub(super) fn load(path: &Path) -> Result<Vec<Source>, String> {
    let bytes = crate::report::portable::read_plan_file(path)?;
    let raw = dataset::strict(&bytes)?;
    if !raw["sources"].as_array().is_some_and(|rows| {
        rows.iter().all(|v| {
            v.as_object()
                .is_some_and(|o| !o.values().any(|v| v.is_null()))
        })
    }) {
        return Err("invalid input plan sources".into());
    }
    let doc: Document = serde_json::from_value(raw).map_err(|_| "invalid input plan")?;
    if doc.format != "seikika.inputs/1" {
        return Err("unsupported input plan".into());
    }
    let mut sources = doc.sources;
    for source in &mut sources {
        source.policy.get_or_insert(doc.policy);
    }
    Ok(sources)
}

impl Source {
    pub(super) fn mode(&self) -> Policy {
        self.policy.unwrap_or(Policy::Live)
    }

    pub(super) fn check(&self, node: &Node, o: &Options) -> Result<(), String> {
        let c = node
            .manifest
            .connectors
            .iter()
            .find(|c| c.name == self.connector)
            .ok_or("unknown planned connector")?;
        if self.sha256.is_some() && matches!(self.mode(), Policy::Live | Policy::Refresh) {
            return Err("live or refresh cannot replace pinned inputs".into());
        }
        if self.mode() != Policy::Live
            && (o.input_cache.is_none()
                || self.procedure.as_ref().is_none_or(|s| s.trim().is_empty())
                || self.max_age_seconds.is_none_or(|s| s == 0)
                || self.expected.is_none())
        {
            return Err(
                "reuse requires --input-cache, procedure, maxAgeSeconds and expected".into(),
            );
        }
        if let Some(expected) = &self.expected {
            let kinds: BTreeSet<_> = c.records.iter().collect();
            if expected.keys().collect::<BTreeSet<_>>() != kinds
                || expected
                    .values()
                    .any(|ids| ids.iter().collect::<BTreeSet<_>>().len() != ids.len())
            {
                return Err("input inventory must cover each declared kind exactly once".into());
            }
        }
        Ok(())
    }

    /// Enforce the operator's inventory and row freshness checks before ingestion.
    pub(in crate::report::bundle) fn verify(&self, rows: &[Record]) -> Result<(), String> {
        if self.mode() != Policy::Live {
            for stamp in rows.iter().filter_map(|r| r.observed_at.as_deref()) {
                super::cache::fresh(
                    self,
                    seikika_connect::hub::parse_rfc3339(stamp).ok_or("invalid observation time")?,
                )?;
            }
        }
        if let Some(expected) = &self.expected {
            let mut wanted: BTreeSet<_> = expected
                .iter()
                .flat_map(|(kind, ids)| ids.iter().map(move |id| (kind, id)))
                .collect();
            if rows.len() != wanted.len()
                || rows
                    .iter()
                    .any(|r| !wanted.remove(&(&r.kind, &r.external_id)))
            {
                return Err("planned input inventory differs".into());
            }
        }
        Ok(())
    }
}
