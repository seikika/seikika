//! Search over entities, documentation pages and API operations.
//!
//! Each snapshot's text is split once into entries with sorted terms. A search finds the entries
//! that match, asks what the caller may see of their entities, and only then weighs and counts
//! what is left, so neither a result, its rank nor the total tells of a document the caller
//! cannot open.

use super::{Document, Documents, Format, markdown, openapi};
use seikika_api::capability::{Published, facet_needs};
use seikika_model::Manifest;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Longest query read, in characters, and most terms it may hold.
const MAX_QUERY: usize = 256;
const MAX_TERMS: usize = 12;
/// How much a word in a title counts beside one in the text.
const TITLE_WEIGHT: f32 = 6.0;

/// One thing a search can find: an entity, a section of a page or an API operation.
#[derive(Debug)]
pub(crate) struct Entry {
    title: String,
    /// Where in the document: a heading's anchor or an operation's key.
    focus: String,
    text: String,
    /// Each term once, in order, with its weight.
    terms: Vec<(String, f32)>,
    /// Words in the text, which long entries are discounted by.
    length: f32,
}

impl Entry {
    fn new(title: &str, context: &str, focus: &str, text: String) -> Self {
        let mut terms: BTreeMap<String, f32> = BTreeMap::new();
        let mut length = 0.0;
        for word in words(&text) {
            length += 1.0;
            *terms.entry(word).or_default() += 1.0;
        }
        for word in words(title) {
            *terms.entry(word).or_default() += TITLE_WEIGHT;
        }
        for word in words(context) {
            *terms.entry(word).or_default() += TITLE_WEIGHT / 2.0;
        }
        Entry {
            title: title.to_owned(),
            focus: focus.to_owned(),
            text,
            terms: terms.into_iter().collect(),
            length,
        }
    }

    /// How well one query term matches: its own word fully, words it begins for half.
    fn weight(&self, term: &str) -> f32 {
        let from = self.terms.partition_point(|(t, _)| t.as_str() < term);
        let mut weight = 0.0;
        for (word, count) in &self.terms[from..] {
            if !word.starts_with(term) {
                break;
            }
            weight += if word == term { *count } else { count * 0.5 };
        }
        weight
    }
}

/// Lowercase words. An identifier such as `createRefund` is also its parts.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() || word.len() > 128 {
            continue;
        }
        let mut part = String::new();
        let mut parts = Vec::new();
        let mut after_lower = false;
        for c in word.chars() {
            if c.is_uppercase() && after_lower {
                parts.push(std::mem::take(&mut part));
            }
            after_lower = c.is_lowercase() || c.is_numeric();
            part.extend(c.to_lowercase());
        }
        if !parts.is_empty() {
            parts.push(part);
            out.append(&mut parts);
        }
        out.push(word.to_lowercase());
    }
    out
}

/// What a search can find in one document.
pub(super) fn entries(document: &Document) -> Vec<Entry> {
    let title = document.title();
    match document.format() {
        Format::Image => Vec::new(),
        Format::Text => vec![Entry::new(title, "", "", document.text().to_owned())],
        Format::Markdown => {
            let sections = markdown::page(document.text(), &|_| None).sections;
            if sections.is_empty() {
                return vec![Entry::new(title, "", "", String::new())];
            }
            sections
                .into_iter()
                .map(|s| match s.level {
                    0 | 1 => Entry::new(title, &s.title, "", s.text),
                    _ => Entry::new(&s.title, title, &s.id, s.text),
                })
                .collect()
        }
        Format::Openapi => {
            let Ok(doc) = document.api() else {
                return vec![Entry::new(title, "", "", String::new())];
            };
            let about = doc["info"]["description"].as_str().unwrap_or_default();
            let mut out = vec![Entry::new(title, "", "", markdown::plain_text(about))];
            out.extend(openapi::operations(doc).iter().map(|o| {
                let about = markdown::plain_text(o.text("description"));
                let text = [o.text("summary"), &about, o.text("operationId")]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                let context = format!("{} {}", title, o.tags().join(" "));
                Entry::new(&o.key(), &context, &o.key(), text)
            }));
            out
        }
    }
}

/// Entities as search entries, made once per snapshot.
pub(super) fn entities<'a>(manifest: &Manifest, p: &'a Published) -> &'a [(String, Entry)] {
    crate::part::<Documents>(p)
        .entities
        .get_or_init(|| entity_entries(manifest, p))
}

/// The title of an entity, from a field everyone who can view it may read.
pub(super) fn entity_title<'a>(manifest: &Manifest, p: &'a Published, id: &'a str) -> &'a str {
    let entities = entities(manifest, p);
    entities
        .binary_search_by(|(e, _)| e.as_str().cmp(id))
        .map_or(id, |at| entities[at].1.title.as_str())
}

/// Entries from the fields everyone who can view an entity may read.
fn entity_entries(manifest: &Manifest, p: &Published) -> Vec<(String, Entry)> {
    let public: BTreeMap<&str, Vec<&str>> = manifest
        .kinds
        .iter()
        .map(|k| {
            let open = ["title", "displayName", "name", "description"]
                .into_iter()
                .filter(|f| {
                    k.fields
                        .get(*f)
                        .is_some_and(|d| facet_needs(d.facet.as_deref()).is_none())
                })
                .collect();
            (k.name.as_str(), open)
        })
        .collect();
    p.derived
        .entities
        .iter()
        .map(|(id, entity)| {
            let field = |name: &str| {
                public
                    .get(entity.kind.as_str())
                    .filter(|open| open.contains(&name))
                    .and_then(|_| entity.fields.get(name)?.as_str())
            };
            let title = field("title")
                .or_else(|| field("displayName"))
                .or_else(|| field("name"))
                // Without one, the name inside the id: the reader sees the kind beside it.
                .unwrap_or_else(|| id.split_once(':').map_or(id, |(_, name)| name));
            let text = field("description").unwrap_or_default().to_owned();
            (id.clone(), Entry::new(title, id, "", text))
        })
        .collect()
}

/// What to search for.
#[derive(Debug, Clone, Default)]
pub(super) struct Query {
    pub(super) terms: Vec<String>,
    pub(super) entities: bool,
    pub(super) pages: bool,
    pub(super) operations: bool,
    /// Only this kind's entities and their documents.
    pub(super) kind: Option<String>,
    /// Only this entity's documents.
    pub(super) entity: Option<String>,
}

/// The terms of a query, each once.
pub(super) fn terms(query: &str) -> Vec<String> {
    let query: String = query.chars().take(MAX_QUERY).collect();
    let mut out: Vec<String> = Vec::new();
    for word in query.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if !word.is_empty() && !out.contains(&word) && out.len() < MAX_TERMS {
            out.push(word);
        }
    }
    out
}

/// Where a match was found: an index into the entity entries, or a document and its entry.
#[derive(Clone)]
enum At {
    Entity(usize),
    Document(Arc<Document>, usize),
}

/// An entry that matches, before anyone's permissions are considered.
pub(super) struct Match {
    pub(super) entity: String,
    at: At,
    weights: Vec<f32>,
    length: f32,
}

impl Match {
    /// The document it is in, whose own facet must also allow the caller.
    pub(super) fn document(&self) -> Option<&Document> {
        match &self.at {
            At::Entity(_) => None,
            At::Document(document, _) => Some(document),
        }
    }
}

impl Query {
    /// The weight of each term in `entry`, when it holds at least half of them.
    fn weigh(&self, entry: &Entry) -> Option<Vec<f32>> {
        let weights: Vec<f32> = self.terms.iter().map(|t| entry.weight(t)).collect();
        let found = weights.iter().filter(|w| **w > 0.0).count();
        (found > 0 && found * 2 >= weights.len()).then_some(weights)
    }

    fn wants_entity(&self, p: &Published, id: &str) -> bool {
        let of_kind = |kind: &String| {
            let entity = p.derived.entities.get(id);
            entity.is_some_and(|e| e.kind.eq_ignore_ascii_case(kind))
        };
        self.entity.as_deref().is_none_or(|e| e == id) && self.kind.as_ref().is_none_or(of_kind)
    }

    fn wants_entry(&self, document: &Document, entry: &Entry) -> bool {
        if document.format() == Format::Openapi && !entry.focus.is_empty() {
            self.operations
        } else {
            self.pages
        }
    }
}

/// Every entry that holds at least half of the terms.
pub(super) fn matches(manifest: &Manifest, p: &Published, query: &Query) -> Vec<Match> {
    let mut out = Vec::new();
    let mut consider = |entity: &str, entry: &Entry, at: At| {
        if let Some(weights) = query.weigh(entry) {
            out.push(Match {
                entity: entity.to_owned(),
                at,
                weights,
                length: entry.length,
            });
        }
    };
    if query.entities {
        let all = entities(manifest, p).iter().enumerate();
        for (at, (id, entry)) in all.filter(|(_, (id, _))| query.wants_entity(p, id)) {
            consider(id, entry, At::Entity(at));
        }
    }
    let wanted = crate::part::<Documents>(p)
        .iter()
        .filter(|(id, _)| query.wants_entity(p, id));
    for (id, document) in wanted.flat_map(|(id, all)| all.iter().map(move |d| (id, d))) {
        for (at, entry) in document.entries().iter().enumerate() {
            if query.wants_entry(document, entry) {
                consider(id, entry, At::Document(document.clone(), at));
            }
        }
    }
    out
}

/// Rank matches the caller may see: the total, and the best `limit`. A page is one result, at
/// its best section.
pub(super) fn rank(
    manifest: &Manifest,
    p: &Published,
    query: &Query,
    visible: Vec<Match>,
    limit: usize,
) -> (usize, Vec<Value>) {
    let count = visible.len() as f32;
    // A term few of the visible matches hold says more than one they all do.
    let rarity: Vec<f32> = (0..query.terms.len())
        .map(|t| {
            let holding = visible.iter().filter(|m| m.weights[t] > 0.0).count() as f32;
            (1.0 + (count - holding + 0.5) / (holding + 0.5)).ln()
        })
        .collect();
    let score = |m: &Match| {
        let discount = 1.2 * (0.25 + 0.75 * (m.length / 100.0).min(10.0));
        let held = m.weights.iter().filter(|w| **w > 0.0).count() as f32;
        let sum: f32 = m
            .weights
            .iter()
            .zip(&rarity)
            .map(|(w, r)| r * w / (w + discount))
            .sum();
        sum * (held / query.terms.len() as f32).powi(2)
    };
    let mut best: BTreeMap<(&str, &str, &str), (f32, &Match)> = BTreeMap::new();
    for m in &visible {
        let (path, focus) = match &m.at {
            At::Entity(_) => ("", ""),
            At::Document(d, at) if d.format() == Format::Openapi => {
                (d.path(), d.entries()[*at].focus.as_str())
            }
            At::Document(d, _) => (d.path(), ""),
        };
        let score = score(m);
        let kept = best
            .entry((m.entity.as_str(), path, focus))
            .or_insert((score, m));
        if score > kept.0 {
            *kept = (score, m);
        }
    }
    let total = best.len();
    // Ties stay in id, path and operation order, so the same search gives the same list.
    let mut ranked: Vec<(f32, &Match)> = best.into_values().collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let results = ranked
        .into_iter()
        .take(limit)
        .map(|(_, m)| result(manifest, p, query, m))
        .collect();
    (total, results)
}

fn result(manifest: &Manifest, p: &Published, query: &Query, m: &Match) -> Value {
    let named = entity_title(manifest, p, &m.entity);
    let kind = p.derived.entities.get(&m.entity).map(|e| e.kind.as_str());
    let mut out = json!({"entity": m.entity, "entityTitle": named, "kind": kind});
    let entry = match &m.at {
        At::Entity(at) => {
            out["type"] = "entity".into();
            &entities(manifest, p)[*at].1
        }
        At::Document(document, at) => {
            let entry = &document.entries()[*at];
            let operation = document.format() == Format::Openapi && !entry.focus.is_empty();
            out["type"] = if operation { "operation" } else { "page" }.into();
            out["path"] = document.path().into();
            out["pageTitle"] = document.title().into();
            if !entry.focus.is_empty() {
                out["focus"] = entry.focus.as_str().into();
            }
            entry
        }
    };
    out["title"] = entry.title.as_str().into();
    out["excerpt"] = excerpt(&entry.text, &query.terms);
    out
}

/// The text around the first match, as runs that are or are not a match.
fn excerpt(text: &str, terms: &[String]) -> Value {
    const BEFORE: usize = 60;
    const LENGTH: usize = 220;
    let chars: Vec<char> = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    // Words as character ranges, with whether a term begins them.
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].is_alphanumeric() {
            at += 1;
            continue;
        }
        let from = at;
        while at < chars.len() && chars[at].is_alphanumeric() {
            at += 1;
        }
        let word: String = chars[from..at]
            .iter()
            .flat_map(|c| c.to_lowercase())
            .collect();
        if terms.iter().any(|t| word.starts_with(t.as_str())) {
            found.push((from, at));
        }
    }
    let first = found.first().map_or(0, |f| f.0);
    let mut from = first.saturating_sub(BEFORE);
    while from > 0 && from < first && chars[from - 1].is_alphanumeric() {
        from += 1;
    }
    let to = (from + LENGTH).min(chars.len());
    let mut runs = Vec::new();
    let mut push = |a: usize, b: usize, hit: bool| {
        if a < b {
            let text: String = chars[a..b].iter().collect();
            runs.push(json!({"text": text, "match": hit}));
        }
    };
    let mut done = from;
    for (a, b) in found.into_iter().filter(|(a, b)| *a >= from && *b <= to) {
        push(done, a, false);
        push(a, b, true);
        done = b;
    }
    push(done, to, false);
    Value::Array(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_found_whole_and_by_part() {
        assert_eq!(
            words("createRefund v2"),
            ["create", "refund", "createrefund", "v2"]
        );
        assert_eq!(words("HTTPServer"), ["httpserver"]);
        assert_eq!(words("Größe_max"), ["größe", "max"]);
        assert_eq!(
            terms("Refund refund, POST /payments"),
            ["refund", "post", "payments"]
        );
        assert_eq!(
            terms(&"a b c d e f g h i j k l m n o p".repeat(100)).len(),
            MAX_TERMS
        );
        assert!(terms(" ./ ").is_empty());
    }

    #[test]
    fn a_word_counts_more_in_a_title_and_less_as_a_prefix() {
        let entry = Entry::new("Refund", "", "", "refunds take days, a refund".into());
        assert_eq!(entry.weight("refund"), TITLE_WEIGHT + 1.0 + 0.5);
        assert_eq!(entry.weight("ref"), (TITLE_WEIGHT + 1.0) * 0.5 + 0.5);
        assert_eq!(entry.weight("fund"), 0.0);
    }

    #[test]
    fn an_excerpt_marks_the_match_and_keeps_markup_as_text() {
        let text = format!("{} <b>Refund</b> it", "word ".repeat(60));
        let runs = excerpt(&text, &["refund".into()]);
        let runs = runs.as_array().unwrap();
        let hit = runs.iter().find(|r| r["match"] == true).unwrap();
        assert_eq!(hit["text"], "Refund");
        let shown: String = runs.iter().filter_map(|r| r["text"].as_str()).collect();
        assert!(shown.contains("<b>Refund</b> it") && shown.chars().count() <= 220);
        assert_eq!(excerpt("", &["x".into()]), json!([]));
    }
}
