//! Operator-local commands for capturing existing store inputs. Neither the
//! command nor the mapping file is part of a bundle or needed for replay.
use super::Node;
use seikika_store::{ExecStore, InputSnapshot, Store};
use serde::Deserialize;
use serde::de::{Error, MapAccess, Visitor};
use std::{collections::BTreeMap, fmt, io::Read, path::Path};

const CONFIG_LIMIT: u64 = 1 << 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    command: Vec<String>,
    epoch: String,
    version: u64,
}

pub(super) struct Stores(BTreeMap<String, Binding>);

// Deserializing straight into a BTreeMap silently replaces duplicate commands.
struct Bindings;

impl<'de> Visitor<'de> for Bindings {
    type Value = Stores;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map of component paths to store bindings")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Stores, M::Error> {
        let mut bindings = BTreeMap::new();
        while let Some((source, binding)) = map.next_entry::<String, Binding>()? {
            if bindings.insert(source, binding).is_some() {
                return Err(M::Error::custom("duplicate input store"));
            }
        }
        Ok(Stores(bindings))
    }
}

fn parse(bytes: &[u8]) -> Result<Stores, String> {
    use serde::Deserializer;
    let invalid = "invalid input store map";
    // Serde also accepts positional arrays for structs. Require object
    // notation, then decode the original bytes to catch repeated members.
    let raw: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| invalid)?;
    if !raw
        .as_object()
        .is_some_and(|o| !o.is_empty() && o.values().all(serde_json::Value::is_object))
    {
        return Err(invalid.into());
    }
    serde_json::Deserializer::from_slice(bytes)
        .deserialize_map(Bindings)
        .map_err(|_| invalid.into())
}

impl Stores {
    /// Validate every requested node and pin before any operator command runs.
    pub(super) fn load(path: Option<&Path>, nodes: &[Node]) -> Result<Self, String> {
        let Some(path) = path else {
            return Ok(Self(BTreeMap::new()));
        };
        if !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= CONFIG_LIMIT)
        {
            return Err("expected a regular input store map up to 1 MiB".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(CONFIG_LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|_| "cannot read input store map")?;
        if bytes.len() as u64 > CONFIG_LIMIT {
            return Err("input store map too large".into());
        }
        let stores = parse(&bytes)?;
        for (source, binding) in &stores.0 {
            if !nodes.iter().any(|node| node.source == *source) {
                return Err("unknown input store component".into());
            }
            if binding.command.first().is_none_or(|s| s.trim().is_empty())
                || binding.command.iter().any(|arg| arg.contains('\0'))
                || binding.epoch.trim().is_empty()
                || binding.epoch.chars().any(char::is_control)
            {
                return Err("invalid input store command or epoch".into());
            }
        }
        Ok(stores)
    }

    /// A selected store supplies all raw records and native values for its node.
    pub(super) fn contains(&self, source: &str) -> bool {
        self.0.contains_key(source)
    }

    /// Request only reads, then discard the adapter before returning the snapshot.
    pub(super) fn capture(&self, source: &str) -> Result<(InputSnapshot, String), String> {
        let binding = self.0.get(source).ok_or("missing input store binding")?;
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "cannot start input store runtime")?
            .block_on(binding.read())
    }
}

impl Binding {
    // Protocol 1 reports the epoch separately. Check both sides of the read
    // even when ExecStore reconnects. The adapter must point at one stable
    // backend throughout capture and return a consistent snapshot.
    async fn read(&self) -> Result<(InputSnapshot, String), String> {
        let store = ExecStore::start(self.command.clone())
            .await
            .map_err(|_| "cannot start input store adapter")?;
        let failed = "cannot read input store";
        let mismatch = "input store epoch or version does not match the pin";
        if store.epoch().await.map_err(|_| failed)? != self.epoch
            || store.input_version().await.map_err(|_| failed)? != self.version
        {
            return Err(mismatch.into());
        }
        let inputs = store.snapshot().await.map_err(|_| failed)?;
        if inputs.version != self.version
            || store.input_version().await.map_err(|_| failed)? != self.version
            || store.epoch().await.map_err(|_| failed)? != self.epoch
        {
            return Err(mismatch.into());
        }
        if inputs.native.iter().any(|v| v.revision == 0) {
            return Err("input store returned an uncommitted native revision".into());
        }
        Ok((inputs, self.epoch.clone()))
    }
}
