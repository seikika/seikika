//! Opt-in authority for independent publishers. Only a controller-supplied
//! file may name principals and capabilities. Nothing is resolved by URL,
//! looked up by the publisher or persisted in a content cache.
mod checks;
mod signature;
#[cfg(test)]
mod tests;

use super::{InputSnapshot, Node, Path, Reader, now, strict, wire::Index};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read};

const LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    format: String,
    reader: String,
    revoked_keys: Vec<String>,
    grants: BTreeMap<String, Grant>,
    attestations: BTreeMap<String, Attestation>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Attestation {
    expires_at: u64,
    signature: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Grant {
    publisher: String,
    key: String,
    issuer: String,
    scope: String,
    state: String,
    expires_at: u64,
    // Source -> kind -> externalId. Source values may be empty for zero rows.
    records: BTreeMap<String, BTreeMap<String, BTreeMap<String, Fields>>>,
    // Part type -> source -> sha256. Required even for empty privileged inputs.
    pins: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    fields: Vec<String>,
    fixed: BTreeMap<String, String>,
}

impl Policy {
    fn read(path: &Path, dir: &Path, origin: Option<&Path>) -> Result<Self, String> {
        let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 {
                return Err("dataset grants cannot be hard linked".into());
            }
        }
        if !meta.is_file() || meta.len() > LIMIT {
            return Err("keep a regular grants file up to 4 MiB outside the dataset".into());
        }
        let file = path.canonicalize().map_err(|e| e.to_string())?;
        let source = origin
            .map(super::remote::directory_origin)
            .transpose()?
            .flatten();
        for dataset in std::iter::once(dir).chain(source.as_deref()) {
            if file.starts_with(dataset.canonicalize().map_err(|e| e.to_string())?) {
                return Err("keep grants outside the dataset and its cache".into());
            }
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("dataset grants exceed 4 MiB".into());
        }
        Self::decode(&bytes)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let raw = strict(bytes)?;
        let policy: Self =
            serde_json::from_value(raw.clone()).map_err(|_| "invalid dataset grants")?;
        if policy.format != "seikika.dataset-grants/1"
            || serde_json::to_value(&policy).map_err(|e| e.to_string())? != raw
        {
            return Err("invalid dataset grants format or shape".into());
        }
        policy.enrollment()?;
        Ok(policy)
    }

    fn grant(&self, path: &str) -> Result<&Grant, String> {
        self.grants
            .get(path)
            .ok_or_else(|| "missing component grant".into())
    }
}

/// Invocation-local authority. The ordinary v1 mode retains its single identity check.
pub(super) struct Trust {
    digest: String,
    max_age: u64,
    last_valid: u64,
    policy: Option<Policy>,
}

impl Trust {
    /// Reload local policy and revocations on every import, including cache hits.
    pub(super) fn load(dir: &Path, reader: &Reader) -> Result<Self, String> {
        Ok(Self {
            digest: reader
                .digest()
                .ok_or("missing trusted dataset digest")?
                .to_owned(),
            last_valid: u64::MAX,
            max_age: reader.max_input_age.ok_or("missing age limit")?,
            policy: reader
                .dataset_grants
                .as_deref()
                .map(|path| Policy::read(path, dir, reader.dataset_origin.as_deref()))
                .transpose()?,
        })
    }

    /// Operator-supplied SHA-256 of the root bytes, mandatory in either mode.
    pub(super) fn digest(&self) -> &str {
        &self.digest
    }

    /// Only a complete grant set can replace the shared identity requirement.
    pub(super) fn active(&self) -> bool {
        self.policy.is_some()
    }

    /// No unplanned grants, implicit inheritance or unverified components.
    pub(super) fn roster(&self, nodes: &[Node]) -> Result<(), String> {
        if let Some(p) = &self.policy {
            let mut paths = p
                .grants
                .keys()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>();
            for node in nodes {
                if node.key.contains('/') || !paths.remove(node.source.as_str()) {
                    return Err("missing or repeated component grant".into());
                }
            }
            if !paths.is_empty() {
                return Err("unused component grant".into());
            }
        }
        Ok(())
    }

    /// Verify the digest already checked by the transport, then restrict part authority.
    pub(super) fn verify(
        &mut self,
        node: &Node,
        index: &Index,
        digest: &str,
    ) -> Result<(), String> {
        if let Some(p) = &self.policy {
            let grant = p.grant(&node.source)?;
            let clock = now();
            grant.identity(&index.identity, clock, self.max_age)?;
            let expires_at = p.verify(grant, &node.source, digest, clock)?;
            self.last_valid = self
                .last_valid
                .min(index.identity.created_at.saturating_add(self.max_age))
                .min(grant.expires_at.saturating_sub(1))
                .min(expires_at.saturating_sub(1));
            grant.parts(node, index)?;
        }
        Ok(())
    }

    /// A later child fetch can outlast any earlier grant, attestation or age limit.
    pub(super) fn finish(&self, clock: u64) -> Result<(), String> {
        if clock > self.last_valid {
            return Err("dataset authorization expired during import".into());
        }
        Ok(())
    }

    /// Check the decoded rows before they reach derivation or any consumer.
    pub(super) fn rows(&self, node: &Node, inputs: &InputSnapshot) -> Result<(), String> {
        if let Some(p) = &self.policy {
            p.grant(&node.source)?.rows(inputs)?;
        }
        Ok(())
    }
}
