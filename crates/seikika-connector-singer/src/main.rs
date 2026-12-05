//! Run an unmodified Singer tap as a subprocess and translate its output into Seikika records.
//!
//! A read-only adapter (docs/design/connector-adapters.md §3): extraction is the tap's, and the
//! adapter keeps Seikika's guarantees whatever the tap prints. It is a tool in the box's standard
//! slot for Singer output, like SARIF for findings. It never declares `actions` or an
//! `external_ids` refresh.
//!
//! `SEIKIKA_CONNECTOR_CONFIG` is a JSON object with these keys:
//!
//! - Name, `name` (default `singer`): the connector's name in the manifest, and the prefix of
//!   every external id. Lowercase letters, digits and hyphens.
//! - Tap command, `source.command`: the tap's argv, such as
//!   `["/opt/taps/tap-shop/bin/tap-shop"]`. It runs directly, without a shell; the adapter appends
//!   `--config`, `--catalog` and `--state` with paths to private temp files, so no credential is
//!   ever on argv.
//! - Catalog, `source.catalog` (optional): a catalog file to use instead of running the tap with
//!   `--discover` at start-up.
//! - Version, `source.version` (optional): the tap's pinned version, logged at start-up.
//! - Tap config, `sourceConfig`: the tap's own config file, with secrets already resolved by the
//!   portal. The adapter adds `emit_activate_version_messages: true`. Every string value of six
//!   or more characters in it is redacted from the tap's stderr and from the adapter's errors and
//!   logs.
//! - Streams, `streams`: tap stream id → `{kind, key?, replicationKey?}`. Each mapped stream
//!   emits records of the kind `<streams.NAME.kind>`, one stream per kind. `key` overrides the
//!   tap's `key_properties`; a stream with no key from either is refused at start-up.
//!   `replicationKey` picks the key for `since` when the tap offers several.
//!
//! Records have external ids `<name>:<stream>/<k1>/<k2>…`, each key value as canonical JSON with
//! `/` and `%` percent-encoded. A record with `_sdc_deleted_at` set becomes a delete. Capabilities
//! are `resync` for every mapped kind and `refresh: {kind: ["since"]}` where the catalog lists a
//! valid replication key and does not force `FULL_TABLE`.
//!
//! A resync closes a kind's snapshot only when the tap sent `ACTIVATE_VERSION` for the stream,
//! every record carried that version, nothing was quarantined, the adapter sent no signal and the
//! tap exited 0. Cursors are kept only from such clean exits, never past a quarantined record. On
//! cancel or deadline the tap's process group gets SIGTERM, then SIGKILL after five seconds.

mod config;
mod driver;
mod id;
mod redact;
mod translate;

use config::{Config, Plan};
use redact::Redactor;
use seikika_connect::sdk::{Out, Source, run_stdio};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use translate::{Mode, Outcome, Translator};

/// The adapter, configured and with its tap's catalog discovered.
struct Singer {
    config: Config,
    plan: Plan,
    tap_config: Value,
    redactor: Redactor,
    /// The bookmarks kept so far: from the portal's `welcome`, then from each clean run.
    kept: Map<String, Value>,
}

impl Singer {
    /// Reads the configuration and the tap's catalog. Any refusal happens here, before
    /// registration.
    async fn start(raw: &str, redactor: &Redactor) -> Result<Self, String> {
        if raw.trim().is_empty() {
            return Err("SEIKIKA_CONNECTOR_CONFIG is not set".into());
        }
        let config = Config::parse(raw)?;
        let tap_config = config.tap_config();
        let catalog = match &config.source.catalog {
            Some(path) => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| format!("cannot read source.catalog {}: {e}", path.display()))?;
                serde_json::from_str(&text)
                    .map_err(|e| format!("source.catalog {} is not JSON: {e}", path.display()))?
            }
            None => driver::discover(&config.source.command, &tap_config, redactor).await?,
        };
        let plan = Plan::new(&config, catalog)?;
        eprintln!(
            "seikika-connector-singer: tap {}{}; streams: {}",
            config.source.command[0],
            config
                .source
                .version
                .as_deref()
                .map(|v| format!(" {v}"))
                .unwrap_or_default(),
            plan.streams
                .iter()
                .map(|(name, s)| format!("{name} → {}", s.kind))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for note in &plan.notes {
            eprintln!("seikika-connector-singer: {note}");
        }
        Ok(Self {
            config,
            plan,
            tap_config,
            redactor: redactor.clone(),
            kept: Map::new(),
        })
    }

    /// What to run for `cmd`, and the state file to give the tap.
    fn mode(&self, cmd: &Value) -> Result<(Mode, Option<Value>), String> {
        match cmd["command"].as_str() {
            Some("resync") => {
                let kinds: BTreeSet<String> = cmd["kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect();
                if kinds.is_empty() {
                    return Err("resync needs at least one kind".into());
                }
                if let Some(k) = kinds.iter().find(|k| self.plan.stream_of(k).is_none()) {
                    return Err(format!("kind `{k}` is not mapped from any stream"));
                }
                // A full read starts from no state (§3.3).
                Ok((Mode::Resync(kinds), None))
            }
            Some("refresh") => {
                let kind = cmd["kind"].as_str().ok_or("refresh needs a kind")?;
                let Some(since) = cmd["since"].as_str() else {
                    return Err("this adapter refreshes only `since` a cursor; it offers no external_ids or selector refresh (docs/design/connector-adapters.md §3.6)".into());
                };
                let (stream, s) = self
                    .plan
                    .stream_of(kind)
                    .ok_or_else(|| format!("kind `{kind}` is not mapped from any stream"))?;
                if s.replication_key.is_none() {
                    return Err(format!(
                        "kind `{kind}` has no replication key, so it offers no `since`; resync it"
                    ));
                }
                let mark: Value = serde_json::from_str(since)
                    .map_err(|_| "the `since` cursor is not a bookmark this adapter wrote")?;
                let mut bookmarks = self.kept.clone();
                bookmarks.insert(stream.clone(), mark);
                Ok((
                    Mode::Since(kind.to_owned()),
                    Some(json!({"bookmarks": bookmarks})),
                ))
            }
            Some(other) => Err(format!(
                "unsupported command `{other}`: this adapter only reads, and declares no actions"
            )),
            None => Err("the command has no name".into()),
        }
    }

    async fn run(&mut self, cmd: &Value, out: &mut Out) -> Result<(), String> {
        let (mode, state) = self.mode(cmd)?;
        let incremental = matches!(mode, Mode::Since(_));
        let translator = Translator::new(
            &self.config.name,
            self.plan.streams.clone(),
            mode,
            self.kept.clone(),
        );
        let catalog = self.plan.catalog_for(translator.selected(), incremental);
        let files = driver::RunFiles {
            config: &self.tap_config,
            catalog: Some(&catalog),
            state: state.as_ref(),
        };
        let finish = driver::run(
            &self.config.source.command,
            files,
            translator,
            &self.redactor,
            out,
        )
        .await?;
        if let Some(kept) = finish.kept {
            self.kept = kept;
        }
        match finish.outcome {
            Outcome::Succeeded | Outcome::Partial => Ok(()),
            Outcome::Failed(why) => Err(why),
            Outcome::Cancelled => Err("the adapter signalled the tap".into()),
        }
    }
}

impl Source for Singer {
    fn name(&self) -> &str {
        &self.config.name
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn capabilities(&self) -> Value {
        self.plan.capabilities()
    }

    fn welcome(&mut self, welcome: &Value) {
        let kept = welcome["state"]
            .as_str()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v["bookmarks"].as_object().cloned());
        if let Some(kept) = kept {
            self.kept = kept;
        }
    }

    async fn handle(&mut self, command: &Value, out: &mut Out) -> Result<(), String> {
        self.run(command, out)
            .await
            .map_err(|e| self.redactor.apply(&e).into_owned())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let raw = std::env::var("SEIKIKA_CONNECTOR_CONFIG").unwrap_or_default();
    let parsed: Value = serde_json::from_str(&raw).unwrap_or_default();
    let redactor = Redactor::from_config(&parsed["sourceConfig"]);
    match Singer::start(&raw, &redactor).await {
        Ok(singer) => run_stdio(singer).await,
        Err(e) => {
            eprintln!("seikika-connector-singer: {}", redactor.apply(&e));
            std::process::exit(2);
        }
    }
}
