//! Carry original v1 packets in datasets. Only the independently supplied
//! local plan may authorize their admission or choose timestamp semantics.
use super::{Plan, check_environment, codec, frames, plan};
use crate::install::hex;
use seikika_connect::hub::now;
use seikika_model::Manifest;
use seikika_store::{MemStore, Record};
use std::collections::BTreeMap;
use std::path::Path;

type Packets = BTreeMap<String, Vec<u8>>;

fn pinned_plan(
    path: &Path,
    manifest: &Manifest,
    skip: &[String],
    state: &str,
    scope: &str,
    issuer: &str,
) -> Result<Plan, String> {
    check_environment()?;
    let plan = Plan::load(path, None)?;
    plan.bind(manifest, skip, state)?;
    if plan.scope != scope || plan.sources.iter().any(|s| s.issuer != issuer) {
        return Err("observation plan does not match dataset scope or issuer".into());
    }
    Ok(plan)
}

/// Read packet bytes unchanged, including any unknown optional extensions.
/// The caller must pass these through dataset_records before publishing.
pub(crate) fn export_packets(
    path: &Path,
    manifest: &Manifest,
    skip: &[String],
    state: &str,
    scope: &str,
    issuer: &str,
) -> Result<Packets, String> {
    let plan = pinned_plan(path, manifest, skip, state, scope, issuer)?;
    let dir = path.parent().ok_or("missing observation directory")?;
    let mut remaining = 128 * 1024 * 1024;
    let mut packets = Packets::new();
    for source in &plan.sources {
        let pin = source.sha256.as_deref().ok_or("missing observation pin")?;
        let bytes = plan::read(
            &dir.join(format!("{pin}.json")),
            remaining.min(32 * 1024 * 1024),
        )?;
        if hex(&bytes) != pin {
            return Err("observation digest mismatch".into());
        }
        remaining -= bytes.len() as u64;
        packets.insert(source.connector.clone(), bytes);
    }
    Ok(packets)
}

/// Reuse v1's checks and connector framing without live fallback, file
/// discovery, or granting the dataset any control over the plan.
pub(crate) fn dataset_records(
    path: &Path,
    manifest: &Manifest,
    skip: &[String],
    state: &str,
    scope: &str,
    issuer: &str,
    packets: &Packets,
) -> Result<Vec<Record>, String> {
    let plan = pinned_plan(path, manifest, skip, state, scope, issuer)?;
    if plan.sources.len() != packets.len() {
        return Err("observation dataset does not match planned sources".into());
    }
    let mut store = MemStore::new();
    for source in &plan.sources {
        let bytes = packets
            .get(&source.connector)
            .ok_or("missing observation part")?;
        let pin = source.sha256.as_deref().ok_or("missing observation pin")?;
        if hex(bytes) != pin {
            return Err("observation digest mismatch".into());
        }
        let packet = codec::decode(bytes)?;
        source.validate(&plan, &packet, now())?;
        store.ingest(&source.connector, &frames(packet, source.timestamped)?);
    }
    Ok(store.snapshot().records)
}
