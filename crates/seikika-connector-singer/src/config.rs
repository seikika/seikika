//! `SEIKIKA_CONNECTOR_CONFIG` and the tap's catalog (docs/design/connector-adapters.md §3.2,
//! §3.3): which streams are read, as which kinds, with which keys and replication keys.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The adapter's configuration, as the crate docs describe it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// The connector name in the manifest; the prefix of every external id.
    #[serde(default = "default_name")]
    pub name: String,
    pub source: SourceConfig,
    /// The tap's own config file. The portal has already resolved secrets in it.
    #[serde(default)]
    pub source_config: Map<String, Value>,
    /// Tap stream id → how it is read.
    pub streams: BTreeMap<String, StreamConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceConfig {
    /// The tap's argv, without `--config`, `--catalog` or `--state`. Run directly, no shell.
    pub command: Vec<String>,
    /// A catalog file to use instead of running the tap with `--discover`.
    pub catalog: Option<PathBuf>,
    /// The tap's pinned version, reported in the start-up log line.
    pub version: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreamConfig {
    pub kind: String,
    /// Key properties that override the tap's `key_properties`.
    pub key: Option<Vec<String>>,
    /// The replication key for `refresh … since`, when the tap offers more than one.
    pub replication_key: Option<String>,
}

fn default_name() -> String {
    "singer".into()
}

fn lower_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Config {
    /// Parses and checks the configuration; the error says what to fix.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let config: Config = serde_json::from_str(raw)
            .map_err(|e| format!("SEIKIKA_CONNECTOR_CONFIG is not a valid configuration: {e}"))?;
        if !lower_name(&config.name) {
            return Err(format!(
                "name `{}` must be lowercase letters, digits and hyphens: it prefixes every external id",
                config.name
            ));
        }
        if config.source.command.first().is_none_or(String::is_empty) {
            return Err("source.command must name the tap's executable".into());
        }
        if config.streams.is_empty() {
            return Err("streams must map at least one tap stream to a kind".into());
        }
        let mut kinds = BTreeSet::new();
        for (stream, s) in &config.streams {
            if !lower_name(&s.kind) {
                return Err(format!(
                    "streams.{stream}.kind `{}` must be lowercase letters, digits and hyphens",
                    s.kind
                ));
            }
            if !kinds.insert(s.kind.as_str()) {
                return Err(format!(
                    "kind `{}` is mapped from more than one stream; map each kind from one stream, so its snapshot and cursor have one source",
                    s.kind
                ));
            }
            if s.key.as_ref().is_some_and(Vec::is_empty) {
                return Err(format!(
                    "streams.{stream}.key must name at least one property"
                ));
            }
        }
        Ok(config)
    }

    /// The tap's config file: `sourceConfig`, with `emit_activate_version_messages` set so an SDK
    /// tap can prove a full read (§2.4).
    pub fn tap_config(&self) -> Value {
        let mut config = self.source_config.clone();
        config.insert("emit_activate_version_messages".into(), json!(true));
        Value::Object(config)
    }
}

/// How one configured stream is read, after discovery.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub kind: String,
    /// The configured key, which wins over the tap's.
    pub key_override: Option<Vec<String>>,
    /// The key from the catalog, used when a `SCHEMA` names none.
    pub discovered_key: Vec<String>,
    /// The replication key, when the stream can be read incrementally (`since`).
    pub replication_key: Option<String>,
    /// The catalog's `forced-replication-method`, if any.
    pub forced: Option<String>,
}

/// The tap's catalog and the configured streams resolved against it.
#[derive(Debug)]
pub struct Plan {
    pub streams: BTreeMap<String, Stream>,
    catalog: Value,
    /// Why a stream offers no `since`, for the start-up log.
    pub notes: Vec<String>,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// The stream-level metadata entry (`breadcrumb: []`) of a catalog stream.
fn stream_metadata(entry: &Value) -> Option<&Value> {
    entry["metadata"]
        .as_array()?
        .iter()
        .find(|m| m["breadcrumb"].as_array().is_some_and(Vec::is_empty))
        .map(|m| &m["metadata"])
}

fn stream_id(entry: &Value) -> Option<&str> {
    entry["tap_stream_id"]
        .as_str()
        .or_else(|| entry["stream"].as_str())
}

impl Plan {
    /// Resolves `config` against a discovered `catalog`. A configured stream the catalog lacks,
    /// or one with no key from config or catalog, is refused: without a stable key a record has no
    /// stable external id (§3.2).
    pub fn new(config: &Config, catalog: Value) -> Result<Self, String> {
        let entries = catalog["streams"]
            .as_array()
            .ok_or("the catalog has no `streams` array")?;
        let mut streams = BTreeMap::new();
        let mut notes = Vec::new();
        for (name, s) in &config.streams {
            let entry = entries
                .iter()
                .find(|e| stream_id(e) == Some(name.as_str()))
                .ok_or_else(|| format!("the tap's catalog has no stream `{name}`"))?;
            let meta = stream_metadata(entry).cloned().unwrap_or(Value::Null);
            let mut discovered_key = strings(&entry["key_properties"]);
            if discovered_key.is_empty() {
                discovered_key = strings(&meta["table-key-properties"]);
            }
            if s.key.is_none() && discovered_key.is_empty() {
                return Err(format!(
                    "stream `{name}` has no key properties; set streams.{name}.key so its records get stable external ids"
                ));
            }
            let valid = strings(&meta["valid-replication-keys"]);
            let forced = meta["forced-replication-method"]
                .as_str()
                .map(str::to_owned);
            let replication_key = if forced.as_deref() == Some("FULL_TABLE") {
                notes.push(format!(
                    "stream `{name}` is forced to FULL_TABLE: no `since`"
                ));
                None
            } else if valid.is_empty() {
                notes.push(format!(
                    "stream `{name}` has no valid replication key: no `since`"
                ));
                None
            } else {
                match (&s.replication_key, valid.as_slice()) {
                    (Some(k), _) if valid.contains(k) => Some(k.clone()),
                    (Some(k), _) => {
                        return Err(format!(
                            "streams.{name}.replicationKey `{k}` is not one of the tap's valid replication keys {valid:?}"
                        ));
                    }
                    (None, [only]) => Some(only.clone()),
                    (None, _) => {
                        notes.push(format!(
                            "stream `{name}` has several replication keys {valid:?}; set streams.{name}.replicationKey to offer `since`"
                        ));
                        None
                    }
                }
            };
            streams.insert(
                name.clone(),
                Stream {
                    kind: s.kind.clone(),
                    key_override: s.key.clone(),
                    discovered_key,
                    replication_key,
                    forced,
                },
            );
        }
        Ok(Self {
            streams,
            catalog,
            notes,
        })
    }

    /// The stream that feeds `kind`.
    pub fn stream_of(&self, kind: &str) -> Option<(&String, &Stream)> {
        self.streams.iter().find(|(_, s)| s.kind == kind)
    }

    /// `register.capabilities`: `resync` for every mapped kind, `since` where the stream has a
    /// replication key. Never `external_ids` and never `actions` (§1, recommendation 3).
    pub fn capabilities(&self) -> Value {
        let resync: Vec<&str> = self.streams.values().map(|s| s.kind.as_str()).collect();
        let refresh: Map<String, Value> = self
            .streams
            .values()
            .filter(|s| s.replication_key.is_some())
            .map(|s| (s.kind.clone(), json!(["since"])))
            .collect();
        let mut caps = json!({"resync": resync, "max_concurrency": 1});
        if !refresh.is_empty() {
            caps["refresh"] = Value::Object(refresh);
        }
        caps
    }

    /// The catalog for one run: `selected` streams selected with their replication method and key,
    /// every other stream deselected.
    pub fn catalog_for(&self, selected: &BTreeSet<String>, incremental: bool) -> Value {
        let mut catalog = self.catalog.clone();
        let Some(entries) = catalog["streams"].as_array_mut() else {
            return catalog;
        };
        for entry in entries {
            let id = stream_id(entry).unwrap_or_default().to_owned();
            let on = selected.contains(&id);
            let mut meta = json!({"selected": on});
            if on && let Some(s) = self.streams.get(&id) {
                match (&s.replication_key, incremental) {
                    (Some(key), true) => {
                        meta["replication-method"] = json!("INCREMENTAL");
                        meta["replication-key"] = json!(key);
                    }
                    // A resync reads the whole table unless the tap forces another method.
                    _ => {
                        meta["replication-method"] =
                            json!(s.forced.clone().unwrap_or_else(|| "FULL_TABLE".into()));
                    }
                }
            }
            let list = entry["metadata"]
                .as_array_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            let mut list: Vec<Value> = list;
            match list
                .iter_mut()
                .find(|m| m["breadcrumb"].as_array().is_some_and(Vec::is_empty))
            {
                Some(m) => {
                    if !m["metadata"].is_object() {
                        m["metadata"] = json!({});
                    }
                    if let (Some(dst), Some(src)) =
                        (m["metadata"].as_object_mut(), meta.as_object())
                    {
                        dst.extend(src.clone());
                    }
                }
                None => list.push(json!({"breadcrumb": [], "metadata": meta})),
            }
            entry["metadata"] = Value::Array(list);
            // Classic taps read the stream-level flag.
            entry["selected"] = json!(on);
        }
        catalog
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(streams: Value) -> Result<Config, String> {
        Config::parse(
            &json!({"name": "shop", "source": {"command": ["tap-shop"]}, "streams": streams})
                .to_string(),
        )
    }

    fn catalog() -> Value {
        json!({"streams": [
            {"tap_stream_id": "orders", "key_properties": ["id"], "schema": {},
             "metadata": [{"breadcrumb": [], "metadata": {"valid-replication-keys": ["updated_at"]}},
                          {"breadcrumb": ["properties", "id"], "metadata": {"inclusion": "automatic"}}]},
            {"tap_stream_id": "lines", "schema": {},
             "metadata": [{"breadcrumb": [], "metadata": {"table-key-properties": ["order_id", "n"],
                                                          "forced-replication-method": "FULL_TABLE"}}]},
            {"tap_stream_id": "logs", "schema": {}, "metadata": []}
        ]})
    }

    #[test]
    fn refuses_what_cannot_give_stable_ids() {
        let two = config(json!({"a": {"kind": "order"}, "b": {"kind": "order"}}));
        assert!(two.unwrap_err().contains("more than one stream"));
        let bad = Config::parse(
            r#"{"name": "Shop", "source": {"command": ["t"]}, "streams": {"a": {"kind": "widget"}}}"#,
        );
        assert!(bad.unwrap_err().contains("lowercase"));
        let keyless = config(json!({"logs": {"kind": "log"}})).unwrap();
        assert!(
            Plan::new(&keyless, catalog())
                .unwrap_err()
                .contains("no key properties")
        );
        let missing = config(json!({"nope": {"kind": "widget"}})).unwrap();
        assert!(
            Plan::new(&missing, catalog())
                .unwrap_err()
                .contains("no stream `nope`")
        );
        let typo = Config::parse(r#"{"source": {"command": ["t"]}, "streams": {}, "stream": {}}"#);
        assert!(typo.unwrap_err().contains("unknown field"));
    }

    #[test]
    fn since_only_where_the_catalog_allows_it() {
        let c = config(
            json!({"orders": {"kind": "order"}, "lines": {"kind": "order-line"},
                              "logs": {"kind": "log", "key": ["ts"]}}),
        )
        .unwrap();
        let plan = Plan::new(&c, catalog()).unwrap();
        assert_eq!(
            plan.capabilities(),
            json!({"resync": ["order-line", "log", "order"], "max_concurrency": 1,
                   "refresh": {"order": ["since"]}})
        );
        assert_eq!(plan.streams["lines"].discovered_key, vec!["order_id", "n"]);
        assert_eq!(plan.notes.len(), 2);
    }

    #[test]
    fn the_run_catalog_selects_only_the_requested_streams() {
        let c =
            config(json!({"orders": {"kind": "order"}, "lines": {"kind": "order-line"}})).unwrap();
        let plan = Plan::new(&c, catalog()).unwrap();
        let cat = plan.catalog_for(&BTreeSet::from(["orders".to_owned()]), true);
        let meta = |i: usize| cat["streams"][i]["metadata"][0]["metadata"].clone();
        assert_eq!(meta(0)["selected"], true);
        assert_eq!(meta(0)["replication-method"], "INCREMENTAL");
        assert_eq!(meta(0)["replication-key"], "updated_at");
        assert_eq!(meta(1)["selected"], false);
        assert_eq!(meta(2)["selected"], false);
        let full = plan.catalog_for(&BTreeSet::from(["lines".to_owned()]), false);
        assert_eq!(
            full["streams"][1]["metadata"][0]["metadata"]["replication-method"],
            "FULL_TABLE"
        );
        assert_eq!(full["streams"][1]["selected"], true);
    }
}
