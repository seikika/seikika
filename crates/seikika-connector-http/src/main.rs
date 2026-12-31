//! Read any JSON REST API from settings. It only reads: every request is a `GET`.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` carries `tool` (the product's name in messages), `url` (the API's
//! base address), optional `auth` (one of `bearer`, `basic`, `headers` and `githubApp`), `headers`
//! and `ca` (a certificate authority to trust as well, PEM), `probe` (a request the API always
//! answers, so that a wrong `url` is not taken for an unknown key), and `kinds`: for each record kind,
//! the request (`get`), where its items are (`items`), how to page (`next`), further requests per
//! item (`with`), and the record's `id` and data (`record`).
//!
//! Operators name the record kinds: the config declares their `kinds`.
//! - A kind with `key`, a pattern, is read by key when someone looks at it, and never stored. The
//!   portal asks with the read `items` about `key:<key>`.
//! - A kind without `key` is read in full, and stored.
//!
//! An expression that is wrong is refused before the connector registers. A key is checked against
//! its pattern and percent-encoded, so it cannot lead a request to another part of the API.

mod client;
mod config;
mod scope;
mod template;

use client::{Api, Failure, Found};
use config::{Config, Kind};
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The read a kind with `key` answers.
const READ: &str = "items";
/// What a key's external id starts with.
const KEY: &str = "key:";

struct Http {
    api: Api,
    kinds: BTreeMap<String, Kind>,
}

fn told(out: &mut Out, failure: Failure) -> String {
    if let Some(secs) = failure.retry_after {
        out.retry_after(secs);
    }
    failure.message
}

impl Http {
    fn new(config: Config) -> Result<Self, String> {
        Ok(Http {
            kinds: config.kinds()?,
            api: Api::new(config)?,
        })
    }

    fn named(&self, asked: bool) -> impl Iterator<Item = &String> {
        let kinds = self.kinds.iter();
        kinds.filter_map(move |(name, k)| (k.key.is_some() == asked).then_some(name))
    }

    async fn resync(&self, kinds: &[Value], out: &mut Out) -> Result<(), String> {
        for name in kinds {
            let name = name.as_str().ok_or("kinds must be strings")?;
            let kind = self.kinds.get(name).filter(|k| k.key.is_none());
            let kind = kind.ok_or_else(|| format!("{name} is not read in full"))?;
            let found = self.api.read(kind, None).await;
            let Found::Items(items) = found.map_err(|f| told(out, f))? else {
                return Err(format!("{} has no {name}", self.api.tool));
            };
            for item in items {
                let id = item.id.ok_or("a record has no id")?;
                for record in item.records {
                    out.record(name, &id, record);
                }
            }
            out.snapshot_complete(name);
        }
        Ok(())
    }

    async fn items(&self, command: &Value, out: &mut Out) -> Result<(), String> {
        let name = command["kind"].as_str().unwrap_or_default();
        let id = command["external_ids"][0].as_str().unwrap_or_default();
        let kind = self.kinds.get(name);
        let Some((kind, pattern)) = kind.and_then(|k| Some((k, k.key.as_ref()?))) else {
            return Err(format!("{name} is not read by key"));
        };
        let key = id.strip_prefix(KEY).ok_or("a key's id starts with key:")?;
        if !pattern.is_match(key) {
            let tool = &self.api.tool;
            return Err(format!(
                "{key:?} does not look like a key of {tool}'s {name}"
            ));
        }
        match self.api.read(kind, Some(key)).await {
            Ok(Found::Items(items)) => {
                let items: Vec<Value> = items.into_iter().flat_map(|i| i.records).collect();
                out.output(READ, json!(items));
            }
            Ok(Found::Unknown) => out.not_found(name, id),
            Err(failure) => return Err(told(out, failure)),
        }
        Ok(())
    }
}

impl Source for Http {
    fn name(&self) -> &str {
        "http"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        let reads: BTreeMap<&String, [&str; 1]> = self.named(true).map(|k| (k, [READ])).collect();
        let resync: Vec<&String> = self.named(false).collect();
        json!({"resync": resync, "reads": reads})
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        match command["command"].as_str() {
            Some("resync") => {
                let kinds = command["kinds"].as_array().ok_or("kinds required")?;
                self.resync(kinds, out).await
            }
            Some("read") if command["read"] == READ => self.items(command, out).await,
            _ => Err("unsupported command or kind".into()),
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_else(|_| "{}".into());
    let result = serde_json::from_str::<Config>(&config)
        .map_err(|e| {
            // Field errors name the field; type errors can quote a value, such as a token.
            let said = e.to_string();
            if said.starts_with("unknown field") || said.starts_with("missing field") {
                format!("invalid SEIKIKA_CONNECTOR_CONFIG: {said}")
            } else {
                format!(
                    "invalid SEIKIKA_CONNECTOR_CONFIG at line {} column {}",
                    e.line(),
                    e.column()
                )
            }
        })
        .and_then(Http::new);
    match result {
        Ok(source) => run_stdio(source).await,
        Err(error) => {
            eprintln!("seikika-connector-http: {error}");
            std::process::exit(2);
        }
    }
}
