//! The controller either approves exact bytes or delegates an exact roster
//! of raw user records. Native fields, reviews, publications and generated
//! connectors are separately pinned, never inferred from record authority.
use super::super::wire::{DATASET, Identity, Index, PACKET, RECORDS, State};
use super::{Fields, Grant, InputSnapshot, Node};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl Grant {
    /// Bind authority and freshness to this component, independent of its parent.
    pub(super) fn identity(&self, id: &Identity, clock: u64, max_age: u64) -> Result<(), String> {
        if id.issuer != self.issuer
            || id.scope != self.scope
            || self.state.len() > 1024
            || self.state.chars().any(char::is_control)
            || self
                .state
                .split_once(':')
                .is_none_or(|(_, v)| v.trim().is_empty())
            || id.state != State::new(&self.state)?
        {
            return Err("dataset component outside granted issuer, scope or state".into());
        }
        if clock >= self.expires_at
            || clock
                .checked_sub(id.created_at)
                .is_none_or(|age| age > max_age)
        {
            return Err("expired grant or invalid component age".into());
        }
        Ok(())
    }

    /// Child references have separate grants. Every other part consumes one permission.
    pub(super) fn parts(&self, node: &Node, index: &Index) -> Result<(), String> {
        let mut delegated = self.records.keys().collect::<BTreeSet<_>>();
        let mut pinned = BTreeSet::new();
        for (kind, sources) in &self.pins {
            if sources.is_empty() {
                return Err("empty dataset pin group".into());
            }
            for (source, digest) in sources {
                pinned.insert((kind, source, digest));
            }
        }
        for part in index.parts.iter().filter(|p| p.kind != DATASET) {
            if matches!(part.kind.as_str(), RECORDS | PACKET) && delegated.remove(&part.source) {
                if !node.manifest.connectors.iter().any(|c| {
                    c.name == part.source && !c.reserved && !c.package.starts_with("builtin:")
                }) {
                    return Err("built-in dataset sources require exact part pins".into());
                }
            } else if !pinned.remove(&(&part.kind, &part.source, &part.sha256)) {
                return Err("dataset part lacks an exact grant".into());
            }
        }
        if !delegated.is_empty() || !pinned.is_empty() {
            return Err("unused dataset part permission".into());
        }
        Ok(())
    }

    /// Match by the connector identity before local mapping. Exact pins need no second roster.
    pub(super) fn rows(&self, inputs: &InputSnapshot) -> Result<(), String> {
        let mut wanted = BTreeMap::new();
        for (source, kinds) in &self.records {
            for (kind, subjects) in kinds {
                if subjects.is_empty() {
                    return Err("empty dataset subject grant".into());
                }
                for (subject, fields) in subjects {
                    wanted.insert((source, kind, subject), fields);
                }
            }
        }
        for row in &inputs.records {
            if self.records.contains_key(&row.connector) {
                let fields = wanted
                    .remove(&(&row.connector, &row.kind, &row.external_id))
                    .ok_or("unexpected dataset subject or record kind")?;
                fields.check(&row.data)?;
            }
        }
        if !wanted.is_empty() {
            return Err("missing dataset subject".into());
        }
        Ok(())
    }
}

impl Fields {
    fn check(&self, data: &Value) -> Result<(), String> {
        let map = data.as_object().ok_or("expected dataset record fields")?;
        let names = self.fields.iter().collect::<BTreeSet<_>>();
        if names.len() != self.fields.len()
            || names.len() != map.len()
            || names.iter().any(|name| !map.contains_key(*name))
            || self
                .fixed
                .iter()
                .any(|(name, value)| map.get(name).and_then(Value::as_str) != Some(value.as_str()))
        {
            return Err("dataset subject outside granted fields or fixed values".into());
        }
        Ok(())
    }
}
