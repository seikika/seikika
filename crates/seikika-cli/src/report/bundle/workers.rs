//! Operator-selected execution for a single connector. The local map is
//! executable configuration. Neither jobs nor results can choose a command.
mod dispatch;
mod protocol;

use super::{dataset, planner::Source};
use crate::install::hex;
use seikika_store::Record;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

const JOB: &str = "seikika.input-job/1";
const MAP_LIMIT: u64 = 1024 * 1024;
const INVALID: &str = "invalid input worker map";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Map {
    format: String,
    bindings: Vec<Binding>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Binding {
    component: String,
    connector: String,
    issuer: String,
    command: Vec<String>,
    timeout_seconds: u64,
}

/// A grant attached to one validated planner task.
pub(super) struct Worker {
    binding: Binding,
    state: String,
    portal: String,
}

impl Worker {
    /// Separate the cache and job identity from any other execution route.
    pub(super) fn key(&self, local: &str) -> Result<String, String> {
        let bytes = serde_json::to_vec(&(JOB, local, &self.binding, &self.portal, &self.state))
            .map_err(|_| INVALID)?;
        Ok(hex(&bytes))
    }

    /// Return the oldest original clock and the complete checked snapshot.
    pub(super) fn run(&self, task: &str, source: &Source) -> Result<(u64, Vec<Record>), String> {
        protocol::pull(self, task, source)
    }
}

/// Bindings still to match against the selected tree. Validate all of them before dispatch.
pub(super) struct Workers(BTreeMap<(String, String), Binding>);

impl Workers {
    /// Parse a trusted map and deny repeated selectors even for identical commands.
    pub(super) fn load(path: Option<&Path>) -> Result<Self, String> {
        let mut bindings = BTreeMap::new();
        if let Some(path) = path {
            for b in read(path)?.bindings {
                let key = (b.component.clone(), b.connector.clone());
                if bindings.insert(key, b).is_some() {
                    return Err("duplicate input worker binding".into());
                }
            }
        }
        Ok(Self(bindings))
    }

    /// Consume a grant only after the planner has checked the source against the portal.
    pub(super) fn bind(
        &mut self,
        source: &Source,
        state: &str,
        portal: &str,
    ) -> Result<Option<Worker>, String> {
        let key = (source.component.clone(), source.connector.clone());
        let Some(binding) = self.0.remove(&key) else {
            return Ok(None);
        };
        if !token(&binding.issuer)
            || !(1..=3600).contains(&binding.timeout_seconds)
            || binding.command.first().is_none_or(|s| s.trim().is_empty())
            || binding.command.iter().any(|s| s.contains('\0'))
        {
            return Err("invalid input worker issuer, command or timeout".into());
        }
        validate(source)?;
        Ok(Some(Worker {
            binding,
            state: state.into(),
            portal: portal.into(),
        }))
    }

    /// Reject unknown, reserved, skipped or store-owned routes, including late children.
    pub(super) fn finish(self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("input worker does not match a planned connector".into())
        }
    }
}

fn read(path: &Path) -> Result<Map, String> {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAP_LIMIT)
    {
        return Err("expected a regular input worker map up to 1 MiB".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAP_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|_| "cannot read input worker map")?;
    if bytes.len() as u64 > MAP_LIMIT {
        return Err("input worker map too large".into());
    }
    let value = dataset::strict(&bytes).map_err(|_| INVALID)?;
    let map: Map = serde_json::from_value(value.clone()).map_err(|_| INVALID)?;
    // Also reject positional arrays that serde permits for struct values.
    if map.format != "seikika.workers/1"
        || map.bindings.is_empty()
        || serde_json::to_value(&map).map_err(|_| INVALID)? != value
    {
        return Err(INVALID.into());
    }
    Ok(map)
}

fn token(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-:/@".contains(&b))
}

fn validate(source: &Source) -> Result<(), String> {
    if !source.procedure.as_deref().is_some_and(token)
        || source.max_age_seconds.is_none_or(|age| age == 0)
    {
        return Err("input worker needs a procedure and maxAgeSeconds in the input plan".into());
    }
    let expected = source
        .expected
        .as_ref()
        .filter(|e| !e.is_empty())
        .ok_or("input worker needs an explicit roster in the input plan")?;
    for (kind, ids) in expected {
        if ids.iter().any(|id| {
            !seikika_model::schema::connector_messages()
                .is_valid(&json!({"type":"record","kind":kind,"externalId":id,"data":{}}))
        }) {
            return Err("invalid input worker subject".into());
        }
    }
    Ok(())
}
