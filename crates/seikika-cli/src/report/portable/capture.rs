//! A trusted private directory is one coordinated capture. Publish the
//! plan last so no reader can observe a partially filled roster.
use super::codec::{self, Packet, Record};
use super::plan::{Plan, Source, definition};
use crate::install::hex;
use crate::report;
use seikika_connect::hub::{now, parse_rfc3339, rfc3339};
use seikika_model::manifest::Connector;
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

fn record(row: &Value, end: u64) -> Result<Record, String> {
    if row["type"] != "record" || !seikika_model::schema::connector_messages().is_valid(row) {
        return Err("observations require complete record frames without deletions".into());
    }
    let observed = match row.get("observed_at") {
        None => end,
        Some(stamp) => stamp
            .as_str()
            .and_then(|s| parse_rfc3339(s).filter(|t| rfc3339(*t) == s))
            .ok_or("expected canonical UTC observation time")?,
    };
    Ok(Record {
        kind: row["kind"].as_str().ok_or("missing record kind")?.into(),
        external_id: row["externalId"]
            .as_str()
            .ok_or("missing record id")?
            .into(),
        data: row["data"].clone(),
        observed,
    })
}

// Require a successful tool invocation before the runner projects files
// without findings as clean. An older runner refuses the new parser.
fn capture_connector(c: &Connector) -> Result<Connector, String> {
    let mut capture = c.clone();
    if c.package == "builtin:runner"
        && let Some(jobs) = capture
            .config
            .as_mut()
            .and_then(|v| v["jobs"].as_array_mut())
    {
        for job in jobs {
            match job["parse"].as_str().unwrap_or("ndjson") {
                "sarif" if job["per"] != "crate" => job["parse"] = Value::from("sarif-capture"),
                "ndjson" | "exit" | "tally" | "cargo-test" | "clippy" => (),
                _ => {
                    return Err(
                        "unsupported parser for portable capture; use a checked NDJSON job".into(),
                    );
                }
            }
        }
    }
    Ok(capture)
}

pub(super) fn run(plan: &Plan, s: &Source, c: &Connector, root: &Path) -> Result<Packet, String> {
    let rows = report::resync_one(&capture_connector(c)?, None, root, None)?;
    if rows
        .iter()
        .any(|row| row.get("observed_at").is_some() != s.timestamped)
    {
        return Err("observation timestamp presence differs from plan timestamped setting".into());
    }
    let observed = now();
    let native = serde_json::to_vec(&rows).map_err(|e| e.to_string())?;
    let artifact = hex(&native);
    let nonce = tempfile::Builder::new()
        .rand_bytes(30)
        .tempfile()
        .map_err(|e| e.to_string())?;
    let attempt = hex(nonce.path().as_os_str().as_encoded_bytes());
    let packet = Packet {
        format: "seikika.observations/1".into(),
        requires: Vec::new(),
        extensions: Default::default(),
        scope: plan.scope.clone(),
        portal: plan.portal.clone(),
        connector: s.connector.clone(),
        issuer: s.issuer.clone(),
        id: hex(format!("{attempt}:{artifact}").as_bytes()),
        attempt,
        state: plan.state.clone(),
        task: s.task.clone(),
        artifact,
        procedure: s.procedure.clone(),
        observed,
        records: rows
            .iter()
            .map(|row| record(row, observed))
            .collect::<Result<_, _>>()?,
    };
    let bytes = serde_json::to_vec(&packet).map_err(|e| e.to_string())?;
    codec::decode(&bytes)
}

fn publish(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    tmp.write_all(bytes)
        .and_then(|()| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist_noclobber(dir.join(name))
        .map_err(|e| format!("cannot publish observations: {e}"))?;
    Ok(())
}

fn lock(dir: &Path) -> Result<File, String> {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(dir) {
        Ok(()) => (),
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && dir.symlink_metadata().is_ok_and(|m| m.is_dir()) => {}
        Err(e) => return Err(format!("create private capture directory: {e}")),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = dir.symlink_metadata().map_err(|e| e.to_string())?;
        if metadata.mode() & 0o077 != 0 || metadata.uid() != rustix::process::geteuid().as_raw() {
            return Err("capture requires an owner-only directory (0700)".into());
        }
    }
    let path = dir.join(".capture.lock");
    match path.symlink_metadata() {
        Ok(m) if m.is_file() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => return Err("capture lock must be a regular file".into()),
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.lock()
        .map_err(|e| format!("lock observation capture: {e}"))?;
    Ok(file)
}

pub(super) fn acquire(
    plan: &Plan,
    jobs: &[&Connector],
    dir: &Path,
    root: &Path,
) -> Result<Plan, String> {
    if plan.sources.iter().any(|s| s.sha256.is_some()) {
        return Err("live capture requires unpinned sources".into());
    }
    let _lock = lock(dir)?;
    let path = dir.join("plan.json");
    let mut bound = plan.clone();
    for (s, c) in bound.sources.iter_mut().zip(jobs) {
        s.definition = Some(definition(c)?);
    }
    if path.try_exists().map_err(|e| e.to_string())? {
        let existing = Plan::load(&path, None)?;
        let mut request = existing.clone();
        for s in &mut request.sources {
            s.sha256 = None;
        }
        if request != bound {
            return Err("capture directory belongs to another request; use a new directory".into());
        }
        return Ok(existing);
    }
    let mut packets = Vec::new();
    for (s, c) in bound.sources.iter_mut().zip(jobs) {
        let packet = run(plan, s, c, root)?;
        s.validate(plan, &packet, now())?;
        let bytes = serde_json::to_vec(&packet).map_err(|e| e.to_string())?;
        let digest = hex(&bytes);
        publish(dir, &format!("{digest}.json"), &bytes)?;
        s.sha256 = Some(digest);
        super::explain(s, &packet, "executed", "new capture");
        packets.push(packet);
    }
    for (s, p) in bound.sources.iter().zip(&packets) {
        s.validate(plan, p, now())?;
    }
    let bytes = serde_json::to_vec(&bound).map_err(|e| e.to_string())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("capture plan too large".into());
    }
    publish(dir, "plan.json", &bytes)?;
    Ok(bound)
}
