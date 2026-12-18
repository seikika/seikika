//! A fresh attempt binds the complete reply to this dispatch. Authenticating
//! a remote service and pinning its actual data revision are adapter duties.

use super::{JOB, Source, Worker, dataset, dispatch};
use crate::install::hex;
use seikika_connect::hub::{now, parse_rfc3339, rfc3339};
use seikika_store::Record;
use serde_json::{Value, json};

const INVALID: &str = "invalid input worker result";
const STALE: &str = "invalid or stale input worker observation time";

/// Send one job and admit the whole snapshot before reporting success.
pub(super) fn pull(
    worker: &Worker,
    task: &str,
    source: &Source,
) -> Result<(u64, Vec<Record>), String> {
    let nonce = tempfile::Builder::new()
        .rand_bytes(30)
        .tempfile()
        .map_err(|_| "cannot allocate input worker attempt")?;
    let attempt = hex(nonce.path().as_os_str().as_encoded_bytes());
    let b = &worker.binding;
    let request = json!({
        "format":JOB, "task":task, "attempt":attempt, "state":worker.state,
        "issuer":b.issuer, "procedure":source.procedure, "portal":worker.portal,
        "component":b.component,"connector":b.connector,"expected":source.expected
    });
    let mut line = serde_json::to_vec(&request).map_err(|_| "cannot encode input job")?;
    line.push(b'\n');
    let bytes = dispatch::run(b, &line)?;
    let (at, rows) = admit(source, &request, &bytes)?;
    eprintln!(
        "{}",
        json!({
            "event":"input-worker","task":task,"attempt":attempt,
            "issuer":b.issuer,"component":b.component,"connector":b.connector,
            "sha256":hex(&bytes),"records":rows.len(),"oldest":at
        })
    );
    Ok((at, rows))
}

fn admit(source: &Source, request: &Value, bytes: &[u8]) -> Result<(u64, Vec<Record>), String> {
    let reply = dataset::strict(bytes).map_err(|_| INVALID)?;
    if reply.as_object().is_none_or(|o| o.len() != 5)
        || reply["format"] != "seikika.input-result/1"
        || reply["status"] != "complete"
        || reply["job"] != *request
    {
        return Err("incomplete or mismatched input worker result".into());
    }
    let observed = reply["observed"].as_u64().ok_or(STALE)?;
    let records = reply["records"].as_array().ok_or(INVALID)?;
    let mut stream = Vec::new();
    for row in records {
        serde_json::to_writer(&mut stream, row).map_err(|_| INVALID)?;
        stream.push(b'\n');
    }
    let rows = dataset::read_records(&source.connector, &stream).map_err(|_| INVALID)?;
    source.verify(&rows)?;
    let clock = now();
    let lower = clock.saturating_sub(source.max_age_seconds.ok_or(STALE)?);
    if !(lower..=clock).contains(&observed) {
        return Err(STALE.into());
    }
    let mut oldest = observed;
    for row in &rows {
        // Require a canonical UTC second. The shared parser alone accepts
        // normalized dates and drops fractional seconds.
        let at = row.observed_at.as_deref().ok_or(STALE)?;
        let seconds = parse_rfc3339(at).ok_or(STALE)?;
        if !(lower..=observed).contains(&seconds) || rfc3339(seconds) != at {
            return Err(STALE.into());
        }
        oldest = oldest.min(seconds);
    }
    Ok((oldest, rows))
}
