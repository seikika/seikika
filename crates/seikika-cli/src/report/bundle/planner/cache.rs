//! A trusted operator directory is the sharing boundary. Serialize fills
//! across local readers. Publish each complete measurement by atomic rename.
use super::{Source, dataset, hex, now};
use seikika_store::Record;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
const LIMIT: u64 = 32 * 1024 * 1024;

pub(super) fn lock(dir: &Path, dry: bool) -> Result<Option<File>, String> {
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("use a private input cache directory".into());
    }
    if dry {
        return Ok(None);
    }
    let path = dir.join(".input-lock");
    super::super::paths::location(&path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(Some(file))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    task: String,
    collected: u64,
    records: String,
    checksum: String,
}

fn checksum(task: &str, at: u64, data: &str) -> String {
    hex(format!("{task}:{at}:{data}").as_bytes())
}

pub(super) fn fresh(source: &Source, collected: u64) -> Result<(), String> {
    let age = now().checked_sub(collected).ok_or("future cached inputs")?;
    if collected == 0 || age > source.max_age_seconds.ok_or("missing freshness policy")? {
        return Err("expired planned input, request refresh explicitly".into());
    }
    Ok(())
}

pub(super) fn load(
    dir: &Path,
    key: &str,
    source: &Source,
) -> Result<Option<(u64, Vec<Record>)>, String> {
    let path = dir.join(format!("{key}.json"));
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && source.sha256.is_none() => {
            return Ok(None);
        }
        Ok(m) if m.is_file() && m.len() <= LIMIT => {}
        _ => return Err("unavailable or invalid planned input".into()),
    }
    super::super::paths::location(&path)?;
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT || source.sha256.as_ref().is_some_and(|d| *d != hex(&bytes)) {
        return Err("input pin or size mismatch".into());
    }
    let slot: Slot = serde_json::from_slice(&bytes).map_err(|_| "invalid planned input")?;
    if slot.task != key
        || slot.checksum != checksum(key, slot.collected, &slot.records)
        || serde_json::to_vec(&slot).map_err(|e| e.to_string())? != bytes
    {
        return Err("invalid cached input checksum".into());
    }
    fresh(source, slot.collected)?;
    let rows = dataset::read_records(&source.connector, slot.records.as_bytes())?;
    source.verify(&rows)?;
    Ok(Some((slot.collected, rows)))
}

pub(super) fn store(dir: &Path, key: &str, at: u64, rows: &[Record]) -> Result<String, String> {
    let records = String::from_utf8(dataset::records(&rows.iter().collect::<Vec<_>>())?)
        .map_err(|e| e.to_string())?;
    let slot = Slot {
        task: key.into(),
        collected: at,
        checksum: checksum(key, at, &records),
        records,
    };
    let bytes = serde_json::to_vec(&slot).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("planned input exceeds 32 MiB".into());
    }
    let path = dir.join(format!("{key}.json"));
    super::super::paths::location(&path)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(hex(&bytes))
}
