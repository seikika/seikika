//! Public dataset v1. The digest is over the caller's original bytes.
//! Only the named metadata extension point is open to additive changes.
use super::{Node, strict};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const DATASET: &str = "seikika.dataset/1";
pub(super) const RECORDS: &str = "seikika.records/1";
pub(super) const PACKET: &str = "seikika.observations/1";
pub(super) const NATIVE: &str = "seikika.native/1";
pub(super) const ASSESSMENTS: &str = "seikika.assessments/1";
pub(super) const PUBLICATIONS: &str = "seikika.publications/1";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Identity {
    pub id: String,
    pub issuer: String,
    pub scope: String,
    pub state: State,
    #[serde(rename = "createdAt")]
    pub created_at: u64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    scheme: String,
    value: String,
}

impl State {
    /// Split an independently validated state string using the v1 scheme vocabulary.
    pub(super) fn new(state: &str) -> Result<Self, String> {
        let (scheme, value) = state.split_once(':').ok_or("invalid dataset state")?;
        if !matches!(
            scheme,
            "git" | "tree" | "sql" | "image" | "window" | "publication"
        ) {
            return Err("unsupported dataset state scheme".into());
        }
        Ok(Self {
            scheme: scheme.into(),
            value: value.into(),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Index {
    pub format: String,
    #[serde(flatten)]
    pub identity: Identity,
    pub portal: String,
    pub requires: Vec<String>,
    pub extensions: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Snapshot>,
    pub parts: Vec<Part>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Part {
    #[serde(rename = "type")]
    pub kind: String,
    pub source: String,
    pub sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub definition: String,
    pub tree: bool,
    pub skip: Vec<String>,
    pub fixtures: bool,
    pub epoch: Option<String>,
    pub version: u64,
}

pub(super) fn extension(kind: &str) -> Result<&'static str, String> {
    match kind {
        RECORDS | NATIVE => Ok("ndjson"),
        ASSESSMENTS | PUBLICATIONS | PACKET | DATASET => Ok("json"),
        _ => Err("unsupported dataset part type".into()),
    }
}

fn token(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

impl Identity {
    /// Validate the export namespace and the positive collection clock.
    pub(super) fn check(&self) -> Result<(), String> {
        if self.created_at == 0
            || ![&self.scope, &self.id, &self.issuer]
                .iter()
                .all(|s| token(s))
        {
            return Err("invalid dataset identity".into());
        }
        Ok(())
    }
}

const MAX_INDEX: usize = 4 * 1024 * 1024;

impl Index {
    /// Start one component manifest with no extension requirements.
    pub(super) fn new(identity: Identity, node: &Node, snapshot: Option<Snapshot>) -> Self {
        Self {
            format: DATASET.into(),
            identity,
            portal: node.manifest.portal.name.clone(),
            requires: vec![],
            extensions: BTreeMap::new(),
            snapshot,
            parts: vec![],
        }
    }

    /// Produce a manifest only when a v1 reader can parse it within its limit.
    pub(super) fn encode(&self) -> Result<Vec<u8>, String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        Self::parse(&bytes)?;
        Ok(bytes)
    }

    /// Check structure and capabilities before resolving any part references.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_INDEX {
            return Err("dataset manifest exceeds 4 MiB".into());
        }
        let mut raw = strict(bytes)?;
        if raw["format"] != DATASET {
            return Err("unsupported dataset format".into());
        }
        // Extension values are opaque after structural validation. Do not
        // pass their literal keys through serde_json's raw-value adapter.
        for value in raw
            .get_mut("extensions")
            .and_then(Value::as_object_mut)
            .ok_or("expected dataset extensions")?
            .values_mut()
        {
            *value = Value::Null;
        }
        let index: Self =
            serde_json::from_value(raw.clone()).map_err(|_| "invalid dataset manifest")?;
        // Reject extra fields, missing nullable fields and serde's positional structs.
        if serde_json::to_value(&index).map_err(|e| e.to_string())? != raw {
            return Err("invalid dataset shape".into());
        }
        index.identity.check()?;
        if !index.extensions.keys().all(|s| token(s)) {
            return Err("invalid dataset extension name".into());
        }
        if !index.requires.is_empty() {
            return Err("unsupported required dataset extension".into());
        }
        let mut keys = BTreeSet::new();
        for part in &index.parts {
            extension(&part.kind)?;
            if !keys.insert((&part.kind, &part.source)) {
                return Err("duplicate dataset part".into());
            }
        }
        Ok(index)
    }
}
