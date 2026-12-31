//! A fixed read from an operator-selected Zero ETL tool. Only the schema and
//! returned values enter evidence. Query text never becomes process arguments.
use super::{Result, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Text,
    Integer,
    Boolean,
}

type Columns = BTreeMap<String, Kind>;
pub(super) type Schemas = BTreeMap<String, Columns>;
pub(super) type Sources = BTreeMap<String, Source>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    command: Vec<String>,
    #[serde(default)]
    env: Vec<String>,
    pub(super) columns: Columns,
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

pub(super) fn validate(name: &str, columns: &Columns) -> Result<()> {
    if !name.strip_prefix("byo.").is_some_and(identifier)
        || !(1..=128).contains(&columns.len())
        || !columns.keys().all(|s| identifier(s))
    {
        return Err("use lowercase identifiers and 1 to 128 columns per source".into());
    }
    Ok(())
}

pub(super) fn load(flags: &[String]) -> Result<Sources> {
    let mut sources = Sources::new();
    for flag in flags {
        let (alias, path) = flag.split_once('=').ok_or("expected --source NAME=FILE")?;
        let name = format!("byo.{alias}");
        let mut bytes = vec![];
        let file = std::fs::File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err("source definition must be a regular file".into());
        }
        file.take(1048577).read_to_end(&mut bytes)?;
        if bytes.len() > 1048576 {
            return Err("source definition exceeds 1 MiB".into());
        }
        let source: Source =
            serde_json::from_slice(&bytes).map_err(|_| "invalid source definition")?;
        validate(&name, &source.columns)?;
        if source.command.first().is_none_or(String::is_empty)
            || source
                .env
                .iter()
                .any(|key| key.is_empty() || key.contains(['=', '\0']))
            || sources.insert(name, source).is_some()
        {
            return Err("use unique sources with valid command and env arrays".into());
        }
    }
    Ok(sources)
}

pub(super) async fn collect(
    sources: &Sources,
    plan: &BTreeSet<String>,
    snapshot: &mut Snapshot,
) -> Result<()> {
    for (name, source) in sources {
        if !plan.contains(name) {
            continue;
        }
        let bytes = run(source).await.map_err(|e| format!("{name}: {e}"))?;
        let rows = decode(&bytes, &source.columns).map_err(|e| format!("{name}: {e}"))?;
        snapshot.tables.insert(name.clone(), rows);
    }
    Ok(())
}

async fn run(source: &Source) -> Result<Vec<u8>> {
    let mut cmd = Command::new(&source.command[0]);
    cmd.args(&source.command[1..])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for key in std::iter::once("PATH").chain(source.env.iter().map(String::as_str)) {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|_| "cannot start source command")?;
    #[cfg(unix)]
    let id = child.id();
    let result = timeout(Duration::from_secs(60), async {
        const LIMIT: u64 = 16 * 1024 * 1024;
        let mut bytes = vec![];
        child
            .stdout
            .take()
            .ok_or("missing stdout")?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .await?;
        if bytes.len() as u64 > LIMIT {
            return Err("source result exceeds 16 MiB".into());
        }
        if !child.wait().await?.success() {
            return Err("source command failed".into());
        }
        Ok(bytes)
    })
    .await;
    if !matches!(result, Ok(Ok(_))) {
        #[cfg(unix)]
        if let Some(pid) = id.and_then(|n| rustix::process::Pid::from_raw(n as i32)) {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
        let _ = child.kill().await;
    }
    result.map_err(|_| "source command timed out")?
}

fn decode(bytes: &[u8], columns: &Columns) -> Result<Vec<Vec<Value>>> {
    let mut data: Value = serde_json::from_slice(bytes).map_err(|_| "invalid source JSON")?;
    if data.get("error").is_some_and(|v| !v.is_null())
        || data.get("incomplete") == Some(&Value::Bool(true))
    {
        return Err("source reported incomplete data".into());
    }
    let rows = if data.is_object() {
        &mut data["rows"]
    } else {
        &mut data
    };
    let rows = rows
        .as_array_mut()
        .ok_or("expected an array of source rows")?;
    if rows.len() > 100000 {
        return Err("source exceeds 100000 rows".into());
    }
    rows.iter_mut()
        .map(|row| {
            columns
                .iter()
                .map(|(key, kind)| {
                    let v = row
                        .get_mut(key)
                        .ok_or_else(|| format!("missing column {key}"))?
                        .take();
                    match (kind, &v) {
                        (_, Value::Null)
                        | (Kind::Text, Value::String(_))
                        | (Kind::Boolean, Value::Bool(_)) => Ok(v),
                        (Kind::Integer, _) if v.is_i64() => Ok(v),
                        _ => Err(format!("wrong type for column {key}").into()),
                    }
                })
                .collect()
        })
        .collect()
}
