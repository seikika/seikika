//! What the last look at the files found, kept by the portal as this connector's cursor.
//!
//! A connector that starts while a file is broken cannot tell what the file declared, and so
//! could not call any read complete: nothing that was removed anywhere would go away. Nor would it
//! know which repository holds what the file declared. The portal already stores one text per
//! connector and returns it in `welcome`, so the last look goes there.

use super::{Catalog, Claims, Config, Dead, Entity, Known, Look, State};
use crate::GitFiles;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use seikika_connector_backstage::model::EntityRef;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufWriter, Read as _, Write};

/// The longest text to keep. A message to the portal holds 8 MiB.
const MAX_KEPT: usize = 4 << 20;
/// How much JSON a kept text may hold, to bound the memory that reading it back takes.
const MAX_JSON: usize = 512 << 20;

/// The settings that decide what is read and whom it may decide on. After a change of any, the
/// entities kept say nothing: a repository taken off `orgFrom` must not bring its groups back.
fn settings(source: &GitFiles, config: &Config) -> Value {
    let mut settings = json!({"org": source.org, "root": source.root, "api": source.api,
        "paths": source.paths, "deployment": config.deployment, "orgFrom": config.org_from});
    if let Some(remote) = &source.remote {
        settings["host"] = remote.scope().clone();
    }
    settings
}

/// What a text holds. It borrows, because a catalog can be large.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept<'a> {
    v: u8,
    settings: Value,
    known: &'a Known,
    claims: &'a Claims,
    entities: Option<Vec<(&'a str, &'a str, &'a Value)>>,
    org_known: bool,
    whole: bool,
    indexes: &'a BTreeSet<(String, String)>,
    dead: &'a Dead,
}

/// The text to keep for `catalog`, without the entities if they make it too long, and empty if it
/// still is. It is never left out: an old text could bring back people who have been removed since.
pub fn keep(source: &GitFiles, config: &Config, catalog: &Catalog, state: &State) -> String {
    let entities = catalog.entities.iter();
    let entities = entities.map(|e| (e.repo.as_str(), e.path.as_str(), &e.doc));
    let mut kept = Kept {
        v: 1,
        settings: settings(source, config),
        known: &state.known,
        claims: &state.claims,
        entities: Some(entities.collect()),
        org_known: catalog.org_known,
        whole: catalog.whole,
        indexes: &catalog.indexes,
        dead: &catalog.dead,
    };
    pack(&kept)
        .or_else(|| {
            kept.entities = None;
            pack(&kept)
        })
        .unwrap_or_default()
}

/// A writer that refuses more than it has room for.
struct Room<W> {
    left: usize,
    inner: W,
}

impl<W: Write> Write for Room<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.left = self
            .left
            .checked_sub(bytes.len())
            .ok_or_else(|| std::io::Error::other("too long"))?;
        self.inner.write_all(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn pack(kept: &Kept) -> Option<String> {
    let text = Room {
        // Base64 writes four characters for three bytes.
        left: MAX_KEPT / 4 * 3,
        inner: Vec::new(),
    };
    // Compressing one small piece after the other is slow.
    let mut json = BufWriter::with_capacity(
        1 << 16,
        Room {
            left: MAX_JSON,
            inner: GzEncoder::new(text, Compression::default()),
        },
    );
    serde_json::to_writer(&mut json, kept).ok()?;
    let packed = json.into_inner().ok()?.inner.finish().ok()?;
    Some(BASE64_STANDARD.encode(packed.inner))
}

fn unpack(text: &str) -> Option<Value> {
    let bytes = BASE64_STANDARD.decode(text).ok()?;
    let mut json = Vec::new();
    let mut unpacked = GzDecoder::new(bytes.as_slice()).take(MAX_JSON as u64);
    unpacked.read_to_end(&mut json).ok()?;
    let kept: Value = serde_json::from_slice(&json).ok()?;
    (kept["v"] == 1).then_some(kept)
}

/// The state that a kept text stands for. Which repository holds each entity outlives a change of
/// the settings, because the ids stay the same. None if the text cannot be read, which is then a
/// first start.
pub fn restore(source: &GitFiles, config: &Config, text: &str) -> Option<State> {
    let mut kept = unpack(text)?;
    let known: Known = serde_json::from_value(kept["known"].take()).ok()?;
    // Not in a text of 0.20.
    let dead = serde_json::from_value(kept["dead"].take()).unwrap_or_default();
    // Not in a text of a connector that did not keep them, which then trusts fewer claims.
    let claims = serde_json::from_value(kept["claims"].take()).unwrap_or_default();
    let last = (kept["settings"] == settings(source, config))
        .then(|| catalog(kept))
        .flatten();
    let last = last.map(|catalog| Look {
        at: None,
        catalog,
        kept: String::new(),
        answered: BTreeSet::new(),
    });
    Some(State {
        known,
        claims,
        dead,
        last,
    })
}

fn catalog(mut kept: Value) -> Option<Catalog> {
    let entities = serde_json::from_value::<Vec<(String, String, Value)>>(kept["entities"].take());
    let entities = entities.ok()?.into_iter().map(|(repo, path, doc)| {
        let reference = EntityRef::of(&doc)?;
        Some(Entity {
            reference,
            repo,
            path,
            doc,
        })
    });
    Some(Catalog {
        entities: entities.collect::<Option<_>>()?,
        org_known: kept["orgKnown"].as_bool()?,
        whole: kept["whole"].as_bool()?,
        indexes: serde_json::from_value(kept["indexes"].take()).ok()?,
        ..Catalog::default()
    })
}
