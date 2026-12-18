//! A public projection of an offline parent's accepted children. The caller authenticates
//! the entire snapshot independently, including these receipts, before decoding this section.

use super::{Accepted, Audience, MAX_BYTES, Manifest, ReportPublications, Source, now, parse};
use seikika_authz::authn::unix_seconds;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::RwLock;

/// Keep the digest of the transport bytes separately from the digest of the action-free
/// report. Only the parent that accepted the original bytes can attest to the first.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Frozen {
    binding: String,
    digest: String,
    report: String,
    report_sha256: String,
    accepted_at: u64,
    confirmed_at: u64,
    commit: Option<String>,
    resets: u64,
    token_expires: Option<String>,
}

impl ReportPublications {
    /// Capture fresh public reports for a trusted offline snapshot. Failed and stale sources
    /// cannot be omitted, nor can a publisher verifier's authority be transferred.
    pub fn freeze_public(&self) -> Result<Value, String> {
        let time = now();
        let sources = self.sources.read().map_err(|_| "publication lock failed")?;
        let mut entries = Map::new();
        for source in sources.iter().filter(|s| s.audience == Audience::Public) {
            let entry = source
                .freeze(time)
                .map_err(|e| format!("report source {}: {e}", source.key))?;
            entries.insert(source.key.clone(), entry);
        }
        Ok(Value::Object(entries))
    }

    /// Restore the public sources of the same manifest after authenticating the enclosing
    /// snapshot. The caller supplies the local decisions root. No transport, verifier, or
    /// server memory is consulted, even if a caller asks the result to refresh.
    pub fn from_frozen_public(
        root: &Path,
        manifest: &Manifest,
        value: &Value,
    ) -> Result<Self, String> {
        let entries = value.as_object().ok_or("invalid frozen report sources")?;
        let time = now();
        let mut sources = Vec::new();
        for (key, config) in manifest.federation.iter().flat_map(|f| &f.report_sources) {
            if Audience::of(config)? != Audience::Public {
                continue;
            }
            let entry = entries
                .get(key)
                .ok_or_else(|| format!("missing frozen report source {key}"))?;
            let mut source = Source::declared(key, config);
            source
                .restore(entry, time)
                .map_err(|e| format!("report source {key}: {e}"))?;
            sources.push(source);
        }
        if entries.len() != sources.len() {
            return Err("unexpected frozen report source".into());
        }
        Ok(Self {
            root: Some(root.to_owned()),
            sources: RwLock::new(sources),
            frozen: true,
            ..Default::default()
        })
    }
}

impl Source {
    fn binding(&self) -> Result<String, String> {
        let config =
            serde_json::to_string(&(&self.key, &self.config)).map_err(|e| e.to_string())?;
        Ok(super::fetch::hex(&config))
    }

    fn fresh_publication(&self, time: u64) -> Result<&Accepted, String> {
        if self.config.publisher.is_some() {
            return Err("publisher verification requires live collection".into());
        }
        if self.error.is_some() || self.status(time) != "fresh" {
            return Err("a fresh successful read is required".into());
        }
        let accepted = self.accepted.as_ref().ok_or("no accepted report")?;
        if accepted.accepted_at > accepted.confirmed_at || accepted.confirmed_at > time {
            return Err("invalid publication receipt times".into());
        }
        if let Some(as_of) = accepted.report["publication"]
            .get("asOf")
            .filter(|v| !v.is_null())
            && as_of
                .as_str()
                .and_then(unix_seconds)
                .is_none_or(|t| t > time)
        {
            return Err("invalid publication asOf".into());
        }
        if self
            .token_expires
            .as_deref()
            .is_some_and(|at| unix_seconds(at).is_none_or(|expiry| expiry <= time))
        {
            return Err("expired or invalid read token lifetime".into());
        }
        Ok(accepted)
    }

    fn freeze(&self, time: u64) -> Result<Value, String> {
        let accepted = self.fresh_publication(time)?;
        let report = accepted.report.to_string();
        if report.len() as u64 > MAX_BYTES {
            return Err("frozen report exceeds the publication limit".into());
        }
        serde_json::to_value(Frozen {
            binding: self.binding()?,
            digest: accepted.digest.clone(),
            report_sha256: super::fetch::hex(&report),
            report,
            accepted_at: accepted.accepted_at,
            confirmed_at: accepted.confirmed_at,
            commit: accepted.commit.clone(),
            resets: self.resets,
            token_expires: self.token_expires.clone(),
        })
        .map_err(|e| e.to_string())
    }

    fn restore(&mut self, entry: &Value, time: u64) -> Result<(), String> {
        let frozen = Frozen::deserialize(entry).map_err(|_| "invalid frozen publication")?;
        if frozen.binding != self.binding()?
            || frozen.digest.len() != 64
            || !frozen.digest.bytes().all(|b| b.is_ascii_hexdigit())
            || self
                .config
                .digest
                .as_ref()
                .is_some_and(|pin| !pin.eq_ignore_ascii_case(&format!("sha256:{}", frozen.digest)))
        {
            return Err("frozen source binding or digest mismatch".into());
        }
        let (digest, report) = parse(frozen.report.as_bytes())?;
        if digest != frozen.report_sha256 {
            return Err("frozen publication digest mismatch".into());
        }
        let publication = &report["publication"];
        self.accepted = Some(Accepted {
            epoch: publication["epoch"].as_str().map(str::to_owned),
            version: publication["inputVersion"].as_u64(),
            as_of: publication["asOf"].as_str().map(str::to_owned),
            report,
            digest: frozen.digest,
            accepted_at: frozen.accepted_at,
            confirmed_at: frozen.confirmed_at,
            commit: frozen.commit,
            etag: None,
            publisher: None,
        });
        self.resets = frozen.resets;
        self.token_expires = frozen.token_expires;
        self.fresh_publication(time)?;
        Ok(())
    }
}
