//! Documents attached to catalog entities (docs/design/documents.md): Markdown pages, API
//! definitions and images that connectors send as records and `kinds[].documents` rules place.
//!
//! A document is content someone else wrote. It is parsed here into a small tree of typed nodes
//! (never HTML), and who may read it is decided by its entity and its rule's facet, in the page,
//! the navigation, the links between pages and search alike.

mod markdown;
mod openapi;
mod room;
mod routes;
mod search;

use axum::{Extension, Router};
use room::Room;
use seikika_api::capability::{
    AppState, Capability, Guard, Projection, Published, Reader, Source, Visibility,
};
use seikika_derive::{Derived, Diagnostic};
use seikika_expr::{Expr, ExprValue, with_vars};
use seikika_model::Manifest;
use seikika_model::manifest::DocumentRule;
use seikika_store::InputSnapshot;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Pages, API definitions and images of entities, and search over them.
#[derive(Debug, Default)]
pub(crate) struct DocumentPages {
    /// Bounds the memory that long documents take.
    room: Arc<Room>,
}

impl Capability for DocumentPages {
    fn routes(&self) -> Router<Arc<AppState>> {
        routes::routes().layer(Extension(self.room.clone()))
    }

    fn project(&self, from: &Source) -> Projection {
        let previous = from.previous.and_then(Published::part);
        let (documents, problems) =
            Documents::build(from.manifest, from.inputs, from.derived, previous);
        Projection::new(documents, problems)
    }

    fn prepare(&self, published: &Published) {
        crate::capabilities::part::<Documents>(published).prepare_search();
    }

    fn measure(&self, published: &Published, age: Duration) {
        let indexed = crate::capabilities::part::<Documents>(published).searchable();
        let behind = if indexed { 0 } else { age.as_secs() };
        seikika_telemetry::catalog::set_index_freshness("documents", behind);
    }

    fn fills(&self, manifest: &Manifest, connector: &str, record: &str) -> bool {
        let mut rules = manifest.kinds.iter().flat_map(|kind| &kind.documents);
        rules.any(|rule| {
            let (from, kind) = rule.from_parts();
            kind == record && (from == "*" || from == connector)
        })
    }
}

/// How a document's content is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    Markdown,
    /// OpenAPI 3.x or Swagger 2.0, as YAML or JSON.
    Openapi,
    /// Shown as written: AsyncAPI, GraphQL SDL, protobuf.
    Text,
    /// Base64, shown inside pages that link to it.
    Image,
}

impl Format {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Format::Markdown => "markdown",
            Format::Openapi => "openapi",
            Format::Text => "text",
            Format::Image => "image",
        }
    }
}

/// What a rule's `document` expression gives.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Content {
    path: String,
    format: Format,
    content: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    section: Option<Vec<String>>,
    #[serde(default)]
    position: Option<f64>,
    #[serde(default)]
    source: Option<String>,
}

/// Longest title shown, in characters.
const MAX_TITLE: usize = 200;

/// One document of one entity.
#[derive(Debug)]
pub(crate) struct Document {
    facet: Option<String>,
    content: Content,
    /// Parsed on first use and kept while the content stays the same.
    about: OnceLock<markdown::About>,
    api: OnceLock<Result<Value, String>>,
    entries: OnceLock<Vec<search::Entry>>,
}

impl Document {
    fn new(facet: Option<String>, content: Content) -> Self {
        Document {
            facet,
            content,
            about: OnceLock::new(),
            api: OnceLock::new(),
            entries: OnceLock::new(),
        }
    }

    pub(crate) fn path(&self) -> &str {
        &self.content.path
    }

    pub(crate) fn format(&self) -> Format {
        self.content.format
    }

    pub(crate) fn text(&self) -> &str {
        &self.content.content
    }

    fn section(&self) -> &[String] {
        self.content.section.as_deref().unwrap_or_default()
    }

    /// Where the original is, when that is a web address.
    fn source(&self) -> Option<&str> {
        self.content.source.as_deref().filter(|s| is_web(s))
    }

    /// The title its author gave the navigation, else the document's own, else its file name.
    /// A very long one is cut, because it is repeated in lists and in every search entry.
    pub(crate) fn title(&self) -> &str {
        let title = self.full_title();
        title
            .char_indices()
            .nth(MAX_TITLE)
            .map_or(title, |(end, _)| &title[..end])
    }

    fn full_title(&self) -> &str {
        let given = self.content.title.as_deref().filter(|t| !t.is_empty());
        given
            .or_else(|| self.about().title.as_deref())
            .unwrap_or_else(|| self.path().rsplit('/').next().unwrap_or_default())
    }

    /// What the document says about itself.
    fn about(&self) -> &markdown::About {
        self.about.get_or_init(|| match self.format() {
            Format::Markdown => markdown::about(self.text()),
            Format::Openapi => markdown::About {
                title: self.api().ok().and_then(openapi::title),
                ..Default::default()
            },
            Format::Text | Format::Image => markdown::About::default(),
        })
    }

    /// The parsed API definition, or why it could not be read.
    fn api(&self) -> Result<&Value, &str> {
        self.api
            .get_or_init(|| openapi::parse(self.text()))
            .as_ref()
            .map_err(String::as_str)
    }

    fn entries(&self) -> &[search::Entry] {
        self.entries.get_or_init(|| search::entries(self))
    }

    /// Whether someone who sees `vis` of the entity may read this document.
    pub(crate) fn readable(&self, reader: &Reader, vis: Visibility) -> bool {
        vis.allows(reader, Guard::rule(self.facet.as_deref()))
    }

    fn same(&self, facet: &Option<String>, content: &Content) -> bool {
        &self.facet == facet && &self.content == content
    }
}

/// Every document of one snapshot, by entity, each entity's in navigation order.
#[derive(Debug, Default)]
pub struct Documents {
    by_entity: BTreeMap<String, Vec<Arc<Document>>>,
    /// The snapshot's entities as search entries, in id order, made by the first search.
    entities: OnceLock<Vec<(String, search::Entry)>>,
    /// Whether every document has been split into search entries.
    searchable: AtomicBool,
}

impl Documents {
    pub(crate) fn of(&self, entity: &str) -> &[Arc<Document>] {
        self.by_entity.get(entity).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &Vec<Arc<Document>>)> {
        self.by_entity.iter()
    }

    /// Split every document into search entries. Unchanged documents keep theirs.
    pub(crate) fn prepare_search(&self) {
        for document in self.by_entity.values().flatten() {
            document.entries();
        }
        self.searchable.store(true, Ordering::Relaxed);
    }

    /// Whether [`Documents::prepare_search`] is done.
    pub(crate) fn searchable(&self) -> bool {
        self.searchable.load(Ordering::Relaxed)
    }

    /// Place each record's document on its entity. Documents that have not changed since
    /// `previous` are kept, with what was already parsed from them. The diagnostics name each
    /// rule once per kind of problem, so a bad rule cannot bury the operator's page.
    pub(crate) fn build(
        manifest: &Manifest,
        inputs: &InputSnapshot,
        derived: &Derived,
        previous: Option<&Documents>,
    ) -> (Documents, Vec<Diagnostic>) {
        let mut building = Building {
            derived,
            previous,
            policy: ExprValue::from_json(&Value::Object(manifest.policies.clone())),
            placed: BTreeMap::new(),
        };
        let mut diagnostics = Vec::new();
        for kind in &manifest.kinds {
            for (at, rule) in kind.documents.iter().enumerate() {
                let problems = building.rule(&kind.name, rule, inputs);
                let location = format!("kinds[{}].documents[{at}]", kind.name);
                problems.report(&location, &mut diagnostics);
            }
        }
        let by_entity = building
            .placed
            .into_iter()
            .map(|(entity, documents)| {
                let mut documents: Vec<_> = documents.into_values().collect();
                // Stable, so documents without a position stay in path order after the others.
                documents.sort_by(|a, b| {
                    let position = |d: &Document| d.content.position.unwrap_or(f64::MAX);
                    position(a).total_cmp(&position(b))
                });
                (entity, documents)
            })
            .collect();
        let documents = Documents {
            by_entity,
            entities: OnceLock::new(),
            searchable: AtomicBool::new(false),
        };
        (documents, diagnostics)
    }
}

/// Documents being placed on the entities of a snapshot.
struct Building<'a> {
    derived: &'a Derived,
    previous: Option<&'a Documents>,
    policy: ExprValue,
    /// By entity, then by path.
    placed: BTreeMap<String, BTreeMap<String, Arc<Document>>>,
}

impl Building<'_> {
    /// Place the documents one rule of `kind` gives.
    fn rule(&mut self, kind: &str, rule: &DocumentRule, inputs: &InputSnapshot) -> Problems {
        let mut problems = Problems::default();
        let compiled =
            Expr::compile(&rule.id).and_then(|id| Ok((id, Expr::compile(&rule.document)?)));
        let (id, document) = match compiled {
            Ok(expressions) => expressions,
            Err(e) => {
                problems.add("documents.error", e);
                return problems;
            }
        };
        let (connector, record_kind) = rule.from_parts();
        let records = inputs
            .records
            .iter()
            .filter(|r| r.kind == record_kind && (connector == "*" || r.connector == connector));
        for record in records {
            let added = match place(&id, &document, record, &self.policy) {
                Ok(Some((entity, content))) => self.add(kind, &rule.facet, entity, content),
                Ok(None) => Ok(()),
                Err(e) => Err(("documents.error", e)),
            };
            if let Err((code, e)) = added {
                problems.add(code, format!("{}: {e}", record.external_id));
            }
        }
        problems
    }

    fn add(
        &mut self,
        kind: &str,
        facet: &Option<String>,
        entity: String,
        content: Content,
    ) -> Result<(), (&'static str, String)> {
        let found = self.derived.entities.get(&entity);
        if found.is_none_or(|e| e.kind != kind) {
            return Err(("documents.no-entity", format!("no {kind} {entity}")));
        }
        let kept = self
            .previous
            .and_then(|p| p.of(&entity).iter().find(|d| d.path() == content.path))
            .filter(|d| d.same(facet, &content))
            .cloned();
        match self
            .placed
            .entry(entity)
            .or_default()
            .entry(content.path.clone())
        {
            Entry::Occupied(first) => Err((
                "documents.duplicate",
                format!("another record already gives {}", first.key()),
            )),
            Entry::Vacant(free) => {
                free.insert(
                    kept.unwrap_or_else(|| Arc::new(Document::new(facet.clone(), content))),
                );
                Ok(())
            }
        }
    }
}

/// Problems of one rule: how many of each kind, and the first as an example.
#[derive(Default)]
struct Problems(BTreeMap<&'static str, (usize, String)>);

impl Problems {
    fn add(&mut self, code: &'static str, example: String) {
        self.0.entry(code).or_insert((0, example)).0 += 1;
    }

    fn report(self, location: &str, out: &mut Vec<Diagnostic>) {
        out.extend(self.0.into_iter().map(|(code, (count, example))| {
            let more = match count {
                1 => String::new(),
                n => format!(" (and {} more records)", n - 1),
            };
            Diagnostic {
                code,
                location: location.to_owned(),
                message: format!("{example}{more}"),
            }
        }));
    }
}

/// The entity and content a rule gives one record; `None` when it carries no document.
fn place(
    id: &Expr,
    document: &Expr,
    record: &seikika_store::Record,
    policy: &ExprValue,
) -> Result<Option<(String, Content)>, String> {
    let data = ExprValue::from_json(&record.data);
    let observed_at = ExprValue::from_json(
        &record
            .observed_at
            .as_deref()
            .map_or(Value::Null, Value::from),
    );
    let connector = ExprValue::from_json(&Value::from(record.connector.as_str()));
    let vars = [
        ("record", &data),
        ("observedAt", &observed_at),
        ("connector", &connector),
        ("policy", policy),
    ];
    let (id, document) = with_vars(&vars, |ctx| {
        Ok::<_, String>((id.json_in(ctx)?, document.json_in(ctx)?))
    })?;
    if document.is_null() {
        return Ok(None);
    }
    let Value::String(id) = id else {
        return Err(format!("id must be a string, got {id}"));
    };
    let content: Content =
        serde_json::from_value(document).map_err(|e| format!("document is not valid: {e}"))?;
    if !is_plain_path(&content.path) {
        return Err("document path must be relative, without `.` or `..` segments".into());
    }
    Ok(Some((id, content)))
}

/// A relative path of ordinary segments: what a link inside a page can resolve to.
fn is_plain_path(path: &str) -> bool {
    path.len() <= 1024
        && !path.contains(['\\', '\0'])
        && path.split('/').all(|s| !matches!(s, "" | "." | ".."))
}

/// An `http` or `https` address with a host.
fn is_web(url: &str) -> bool {
    let rest = |scheme: &str| {
        url.get(..scheme.len())
            .filter(|s| s.eq_ignore_ascii_case(scheme))
            .map(|_| &url[scheme.len()..])
    };
    rest("https://")
        .or_else(|| rest("http://"))
        .is_some_and(|host| host.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '['))
        && !url.contains(|c: char| c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_derive::{DerivedState as _, FullRecompute};
    use serde_json::json;
    use std::path::Path;

    /// The documents of `packages/backstage`'s test portal with a repository's records added.
    fn packaged(techdocs: &str) -> (Documents, Vec<Diagnostic>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/backstage/tests");
        let mut manifest = seikika_model::load::load(&root).unwrap().document;
        manifest["policies"]["backstageTechdocs"] = techdocs.into();
        let (manifest, diagnostics) = seikika_model::validate_manifest(&manifest, "seikika.yaml");
        let manifest = manifest.unwrap_or_else(|| panic!("{diagnostics:?}"));
        let mut store = seikika_store::load_fixtures(&root).unwrap();
        let page = |kind: &str, name: &str| {
            json!({"type": "record", "kind": "document", "externalId": format!("{kind}:{name}"),
                "data": {"entityKind": kind, "namespace": "default", "name": name,
                    "path": "index.md", "format": "markdown", "content": format!("# {name}")}})
        };
        store.ingest(
            "repos",
            &[
                page("component", "payments"),
                page("component", "design-system"),
                page("api", "x"),
            ],
        );
        let inputs = store.snapshot();
        let derived = FullRecompute.recompute(&manifest, &inputs);
        Documents::build(&manifest, &inputs, &derived, None)
    }

    fn paths(documents: &Documents, entity: &str) -> Vec<String> {
        let of = documents.of(entity).iter();
        of.map(|d| d.path().to_owned()).collect()
    }

    #[test]
    fn the_backstage_package_shows_api_definitions_and_one_deployments_techdocs() {
        let (documents, diagnostics) = packaged("acme");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(paths(&documents, "component:acme/payments"), ["index.md"]);
        assert_eq!(
            paths(&documents, "component:acme/design-system"),
            ["index.md"]
        );
        assert!(paths(&documents, "component:globex/payments").is_empty());
        // Initech catalogued Acme's API under an alias, and each entry keeps its definition.
        let identity = documents.of("api:acme/identity");
        assert_eq!(identity[0].path(), "acme/definition");
        assert_eq!(identity[0].format(), Format::Openapi);

        let (documents, diagnostics) = packaged("");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(paths(&documents, "component:acme/payments").is_empty());
    }

    #[test]
    fn unchanged_documents_keep_what_was_read_from_them() {
        let content = |text: &str| Content {
            path: "a.md".into(),
            format: Format::Markdown,
            content: text.into(),
            title: None,
            section: None,
            position: None,
            source: None,
        };
        let document = Document::new(None, content("# A"));
        assert!(document.same(&None, &content("# A")));
        assert!(!document.same(&None, &content("# B")));
        assert!(!document.same(&Some("details".into()), &content("# A")));
    }

    #[test]
    fn a_long_title_is_cut_between_characters() {
        let content = json!({"path": "a.md", "format": "markdown",
            "content": format!("# {}", "é".repeat(500))});
        let document = Document::new(None, serde_json::from_value(content).unwrap());
        assert_eq!(document.title(), "é".repeat(MAX_TITLE));
    }

    #[test]
    fn addresses_and_paths_are_strict() {
        for url in ["https://a.example/x", "HTTP://a.example", "http://[::1]/"] {
            assert!(is_web(url), "{url}");
        }
        for url in [
            "https://",
            "https:///x",
            "javascript:x",
            "//a.example",
            "https://a\n.b",
        ] {
            assert!(!is_web(url), "{url}");
        }
        for path in ["a.md", "a/b.c/d"] {
            assert!(is_plain_path(path), "{path}");
        }
        for path in ["", "/a", "a//b", "../a", "a/./b", "a\\b", "a/"] {
            assert!(!is_plain_path(path), "{path}");
        }
    }
}
