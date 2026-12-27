//! What the last look at the files found, kept by the portal as this connector's cursor.
//!
//! A connector that starts while a file is broken cannot tell what the file declared, and so
//! could not call any read complete: nothing that was removed anywhere would go away. Nor would it
//! know which repository holds what the file declared. The portal already stores one text per
//! connector and returns it in `welcome`, so the last look goes there.

use super::{Catalog, Config, Entity, Known, Look, State};
use crate::GitFiles;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use seikika_connector_backstage::model::EntityRef;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Read as _, Write as _};

/// The longest text to keep. A message to the portal holds 8 MiB.
const MAX_KEPT: usize = 4 << 20;
/// How much JSON a kept text may hold, to bound the memory that reading it back takes.
const MAX_JSON: usize = 512 << 20;

/// The settings that decide what is read and whom it may decide on. After a change of any, the
/// entities kept say nothing: a repository taken off `orgFrom` must not bring its groups back.
fn settings(source: &GitFiles, config: &Config) -> Value {
    json!({"org": source.org, "root": source.root, "api": source.api, "paths": source.paths,
        "deployment": config.deployment, "orgFrom": config.org_from})
}

/// The text to keep for `catalog`, without the entities if they make it too long, and empty if it
/// still is. It is never left out: an old text could bring back people who have been removed since.
pub fn keep(source: &GitFiles, config: &Config, catalog: &Catalog, known: &Known) -> String {
    let entities = catalog.entities.iter();
    let entities: Vec<Value> = entities.map(|e| json!([e.repo, e.path, e.doc])).collect();
    let mut kept = json!({"v": 1, "known": known, "settings": settings(source, config),
        "entities": entities, "orgKnown": catalog.org_known, "whole": catalog.whole,
        "indexes": catalog.indexes});
    pack(&kept)
        .or_else(|| {
            kept["entities"] = Value::Null;
            pack(&kept)
        })
        .unwrap_or_default()
}

fn pack(kept: &Value) -> Option<String> {
    let json = Some(kept.to_string()).filter(|json| json.len() <= MAX_JSON)?;
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    packed.write_all(json.as_bytes()).ok()?;
    let text = BASE64_STANDARD.encode(packed.finish().ok()?);
    (text.len() <= MAX_KEPT).then_some(text)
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
    let last = (kept["settings"] == settings(source, config))
        .then(|| catalog(kept))
        .flatten();
    let last = last.map(|catalog| Look {
        at: None,
        catalog,
        kept: String::new(),
        answered: BTreeSet::new(),
    });
    Some(State { known, last })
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
