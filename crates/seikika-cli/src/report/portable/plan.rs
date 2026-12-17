//! The reader owns the plan. A delivered packet cannot select its own
//! audience, task, coverage, freshness horizon or permitted operation.
use super::codec::{self, Packet, State};
use crate::install::hex;
use seikika_model::{Manifest, manifest::Connector};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    format: String,
    pub scope: String,
    pub portal: String,
    pub state: State,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Source {
    pub connector: String,
    pub issuer: String,
    pub task: String,
    pub procedure: String,
    #[serde(default)]
    pub timestamped: bool,
    max_age_seconds: u64,
    expected: BTreeMap<String, Vec<String>>,
    fields: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
}

pub(super) fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= limit)
    {
        return Err("expected a regular observation file within its size limit".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("reading observations: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err("observation file too large".into());
    }
    Ok(bytes)
}

pub(super) fn definition(c: &Connector) -> Result<String, String> {
    serde_json::to_vec(c)
        .map(|bytes| hex(&bytes))
        .map_err(|e| e.to_string())
}

impl Plan {
    /// Decode a trusted request or verify an independently pinned plan.
    pub(super) fn load(path: &Path, digest: Option<&str>) -> Result<Self, String> {
        let bytes = read(path, 4 * 1024 * 1024)?;
        if digest.is_some_and(|d| d != hex(&bytes)) {
            return Err("observation plan digest mismatch".into());
        }
        let raw = codec::strict(&bytes)?;
        if !raw["state"].is_object()
            || !raw["sources"].as_array().is_some_and(|a| {
                a.iter().all(|s| {
                    s.is_object()
                        && ["sha256", "definition"]
                            .iter()
                            .all(|key| s.get(*key).is_none_or(Value::is_string))
                })
            })
        {
            return Err("invalid observation plan shape".into());
        }
        serde_json::from_value(raw).map_err(|_| "invalid observation plan".into())
    }

    /// Match the requested scope and all selected connectors before starting work.
    pub(super) fn bind<'a>(
        &self,
        manifest: &'a Manifest,
        skip: &[String],
        state: &str,
    ) -> Result<Vec<&'a Connector>, String> {
        if self.format != "seikika.plan/1"
            || self.portal != manifest.portal.name
            || !codec::token(&self.portal)
            || !codec::token(&self.scope)
            || !codec::opaque(&self.state.value)
            || state != format!("{}:{}", self.state.scheme, self.state.value)
            || self.sources.is_empty()
        {
            return Err("observation plan does not match portal or requested state".into());
        }
        codec::scheme(&self.state.scheme)?;
        let mut selected: BTreeMap<_, _> = manifest
            .connectors
            .iter()
            .filter(|c| !skip.contains(&c.name))
            .map(|c| (&c.name, c))
            .collect();
        let mut jobs = Vec::new();
        for source in &self.sources {
            let c = selected
                .remove(&source.connector)
                .ok_or("unknown, skipped or duplicate observation connector")?;
            source
                .check(c)
                .map_err(|e| format!("connector {}: {e}", c.name))?;
            jobs.push(c);
        }
        if let Some((name, _)) = selected.first_key_value() {
            return Err(format!(
                "missing observation plan for {name}. Include every selected connector or use --skip explicitly"
            ));
        }
        Ok(jobs)
    }
}

impl Source {
    fn check(&self, c: &Connector) -> Result<(), String> {
        if c.reserved || c.runtime != "in-image" {
            return Err("only user-declared in-image connectors support observations".into());
        }
        if ![&self.connector, &self.issuer, &self.procedure]
            .iter()
            .all(|s| codec::token(s))
            || !codec::digest(&self.task)
            || self.sha256.as_ref().is_some_and(|s| !codec::digest(s))
            || self.max_age_seconds == 0
            || self.max_age_seconds > 604800
        {
            return Err("invalid observation source, pin or maxAgeSeconds (1 to 604800)".into());
        }
        if let Some(d) = &self.definition
            && d != &definition(c)?
        {
            return Err("connector definition changed since capture".into());
        }
        if self.fields.is_empty()
            || self.fields.iter().any(|(k, v)| {
                k.is_empty()
                    || !matches!(
                        v.as_str(),
                        "integer" | "string" | "boolean" | "array" | "object"
                    )
            })
        {
            return Err("declare required observation fields and their types".into());
        }
        self.check_roster(c)
    }

    fn check_roster(&self, c: &Connector) -> Result<(), String> {
        if self.expected.is_empty()
            || self.expected.len() != c.records.len()
            || !c
                .records
                .iter()
                .all(|kind| self.expected.contains_key(kind))
        {
            return Err("expected observation kinds must match the connector".into());
        }
        for (kind, ids) in &self.expected {
            if !codec::token(kind)
                || ids.is_empty()
                || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
                || !ids.iter().all(|id| {
                    codec::opaque(id)
                        && seikika_model::schema::connector_messages().is_valid(
                            &serde_json::json!({
                                "type":"record","kind":kind,"externalId":id,"data":{}
                            }),
                        )
                })
            {
                return Err("invalid or duplicate observation subject".into());
            }
        }
        Ok(())
    }

    /// Check age, roster and required data types against the controller’s expectations.
    pub(super) fn validate(&self, plan: &Plan, p: &Packet, now: u64) -> Result<(), String> {
        if p.scope != plan.scope
            || p.portal != plan.portal
            || p.connector != self.connector
            || p.issuer != self.issuer
            || p.state != plan.state
            || p.task != self.task
            || p.procedure != self.procedure
        {
            return Err("observation scope, issuer, state, task or procedure mismatch".into());
        }
        let mut expected: BTreeSet<_> = self
            .expected
            .iter()
            .flat_map(|(kind, ids)| ids.iter().map(move |id| (kind, id)))
            .collect();
        self.fresh(p.observed, now)?;
        for row in &p.records {
            self.fresh(row.observed, now)?;
            if !expected.remove(&(&row.kind, &row.external_id)) {
                return Err("unexpected observation subject".into());
            }
            if !safe_keys(&row.data)
                || !self
                    .fields
                    .iter()
                    .all(|(k, ty)| matches_type(&row.data[k], ty))
            {
                return Err("invalid observation data or missing required field".into());
            }
        }
        if !expected.is_empty() {
            return Err("incomplete observation roster".into());
        }
        Ok(())
    }

    fn fresh(&self, t: u64, now: u64) -> Result<(), String> {
        if t > now || now - t > self.max_age_seconds {
            return Err("stale or future observation".into());
        }
        Ok(())
    }
}

fn matches_type(value: &Value, ty: &str) -> bool {
    match ty {
        "integer" => value.is_i64(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "string" => value.is_string(),
        _ => false,
    }
}

// The raw_value feature gives these keys special meaning across serde boundaries.
fn safe_keys(value: &Value) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .all(|(k, v)| !k.starts_with("$serde_json::private::") && safe_keys(v)),
        Value::Array(a) => a.iter().all(safe_keys),
        _ => true,
    }
}
