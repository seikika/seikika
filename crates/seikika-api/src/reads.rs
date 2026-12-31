//! Read endpoints behind MCP tools, CLI commands and UI pages (v1-spec §7.2–§7.3, minimal-ui §6):
//! graph neighbourhoods, explanations (field provenance, ownership evidence, rule outcomes),
//! action input options, and the composite page views.

use crate::access::{Caller, Guard, Reader, Visibility, shape_score};
use crate::graphql::{self, Entity, Read, documents};
use crate::routes::{missing_entity, problem};
use crate::state::{AppState, Published};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

mod eligibility;

type S = State<Arc<AppState>>;

/// A reference called `ownedBy` and the applied owner have the same wire
/// name. Keep their origins distinct until each has passed authorization.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Relation {
    Declared(String),
    Field(String),
    AppliedOwner,
}

impl Relation {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Declared(name) | Self::Field(name) => name,
            Self::AppliedOwner => "ownedBy",
        }
    }

    pub(crate) fn into_name(self) -> String {
        match self {
            Self::Declared(name) | Self::Field(name) => name,
            Self::AppliedOwner => "ownedBy".into(),
        }
    }

    fn source_field(&self) -> &str {
        match self {
            Self::AppliedOwner => "ownership",
            // Preserve the catalog's existing guard for mapped ownership.
            Self::Declared(name) if name == "ownedBy" => "ownership",
            _ => self.name(),
        }
    }
}

type Link = (Relation, String);
type Neighbors<T = Link> = BTreeMap<String, Vec<T>>;

/// The snapshot already stores incoming declared edges and outgoing fields.
/// Invert each only if a reader needs the other direction.
#[derive(Debug, Default)]
pub(crate) struct RelationIndex {
    // Many sources can share one declared (relation, target) pair.
    declared_targets: OnceLock<Neighbors<Arc<Link>>>,
    field_sources: OnceLock<Neighbors>,
}

fn matching<'a, T: std::borrow::Borrow<Link> + 'a>(
    index: &'a Neighbors<T>,
    id: &str,
    relation: Option<&'a str>,
) -> impl Iterator<Item = Link> + 'a {
    index
        .get(id)
        .into_iter()
        .flatten()
        .map(|link| link.borrow())
        .filter(move |(rel, _)| relation.is_none_or(|name| name == rel.name()))
        .cloned()
}

/// Outgoing references of each entity: declared relations (inverse of inbound), then its `ref`
/// fields and applied owner. Unauthorized: a caller sees them through [`visible_outgoing`] only.
fn outgoing_many(
    s: &AppState,
    p: &Published,
    ids: &BTreeSet<&str>,
    relation: Option<&str>,
) -> Neighbors {
    let targets = p.by_field.relations.declared_targets.get_or_init(|| {
        let mut index = Neighbors::<Arc<Link>>::new();
        for (target, entity) in &p.derived.entities {
            for (name, sources) in &entity.inbound {
                if sources.is_empty() {
                    continue;
                }
                let link = Arc::new((Relation::Declared(name.clone()), target.clone()));
                for source in sources {
                    index.entry(source.clone()).or_default().push(link.clone());
                }
            }
        }
        index
    });
    let mut out = Neighbors::new();
    for &id in ids {
        let links = out.entry(id.to_owned()).or_default();
        links.extend(matching(targets, id, relation));
        if let Some(entity) = p.derived.entities.get(id) {
            links.extend(field_edges(s, p, entity, relation));
        }
    }
    out
}

/// The caller's visibility of each id, asked in batches.
pub(crate) async fn visibilities(
    s: &AppState,
    caller: &Caller,
    ids: &BTreeSet<String>,
) -> Result<BTreeMap<String, Visibility>, Response> {
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(500) {
        for (id, v) in chunk.iter().zip(s.visibility(caller, chunk).await?) {
            out.insert((*id).to_owned(), v);
        }
    }
    Ok(out)
}

/// Both endpoints and the source field must be visible, in either traversal direction.
fn readable_edge(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    vis: &BTreeMap<String, Visibility>,
    source: &str,
    rel: &Relation,
    target: &str,
) -> bool {
    if !vis.get(target).is_some_and(|v| v.view) {
        return false;
    }
    let field = p
        .derived
        .entities
        .get(source)
        .and_then(|e| s.manifest.kinds.iter().find(|k| k.name == e.kind))
        .and_then(|k| k.fields.get(rel.source_field()));
    vis.get(source)
        .is_some_and(|v| v.allows(&caller.reader, Guard::field(field)))
}

/// Whether the caller may see who owns `id`, and so find it among what a team owns.
pub fn owner_is_visible(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    id: &str,
    vis: Visibility,
) -> bool {
    let kind = p.derived.entities.get(id).map(|e| &e.kind);
    let Some(kind) = s.manifest.kinds.iter().find(|k| Some(&k.name) == kind) else {
        return false;
    };
    ["owner", "ownership"]
        .iter()
        .all(|field| vis.allows(&caller.reader, Guard::field(kind.fields.get(*field))))
}

/// Catalog reads and portable views show declared inbound relations. The
/// interactive page and graph also follow references stored on other entities.
pub(crate) enum Incoming {
    Declared,
    WithFields,
}

/// Authorized neighbors keyed by the requested entity IDs.
#[derive(Default)]
pub(crate) struct Relations {
    pub(crate) outbound: Neighbors,
    pub(crate) inbound: Neighbors,
}

/// Discover and authorize a whole page before any endpoint groups or limits edges.
pub(crate) async fn readable_relations(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    ids: &BTreeSet<&str>,
    incoming: Incoming,
) -> Result<Relations, Response> {
    if ids.is_empty() {
        return Ok(Relations::default());
    }
    let mut outbound = outgoing_many(s, p, ids, None);
    let mut inbound = incoming_many(s, p, ids, None, incoming);
    let ends = outbound
        .values()
        .chain(inbound.values())
        .flatten()
        .map(|(_, id)| id.clone())
        .chain(outbound.keys().cloned())
        .collect();
    let vis = visibilities(s, caller, &ends).await?;
    for (from, links) in &mut outbound {
        links.retain(|(rel, to)| readable_edge(s, p, caller, &vis, from, rel, to));
    }
    for (to, links) in &mut inbound {
        links.retain(|(rel, from)| readable_edge(s, p, caller, &vis, from, rel, to));
    }
    Ok(Relations { outbound, inbound })
}

/// Render one entity's relation arrays. Limit only after authorization.
pub(crate) async fn relation_arrays(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    id: &str,
    incoming: Incoming,
    limit: Option<usize>,
) -> Result<(Vec<Value>, Vec<Value>), Response> {
    let ids = BTreeSet::from([id]);
    let relations = readable_relations(s, p, caller, &ids, incoming).await?;
    let limit = limit.unwrap_or(usize::MAX);
    let out = relations
        .outbound
        .into_values()
        .flatten()
        .take(limit)
        .map(|(r, t)| json!({"relation": r.name(), "to": t}))
        .collect();
    let into = relations
        .inbound
        .into_values()
        .flatten()
        .take(limit)
        .map(|(r, f)| json!({"relation": r.name(), "from": f}))
        .collect();
    Ok((out, into))
}

/// The entities a kind's `display.through` reaches from `id`, over edges the caller may read at
/// every step. Lists without an entity are left out.
pub(crate) async fn through_arrays(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    id: &str,
) -> Result<Vec<Value>, Response> {
    let kind = p.derived.entities.get(id).map(|e| &e.kind);
    let kind = s.manifest.kinds.iter().find(|k| Some(&k.name) == kind);
    let mut out = Vec::new();
    for through in kind
        .and_then(|k| k.display.as_ref())
        .into_iter()
        .flat_map(|d| &d.through)
    {
        let mut reached = BTreeSet::from([id.to_owned()]);
        for step in &through.path {
            let ids = reached.iter().map(String::as_str).collect();
            let edges = readable_relations(s, p, caller, &ids, Incoming::Declared).await?;
            let (sides, name) = match step.strip_prefix('^') {
                Some(name) => (edges.inbound, name),
                None => (edges.outbound, step.as_str()),
            };
            reached = sides
                .into_values()
                .flatten()
                .filter(|(relation, _)| relation.name() == name)
                .map(|(_, to)| to)
                .collect();
        }
        reached.remove(id);
        if !reached.is_empty() {
            out.push(crate::view::through(through, reached));
        }
    }
    Ok(out)
}

/// Resolve an implicit scalar field edge. An explicit named relation owns its graph edges,
/// even when a compatibility field preserves an unresolved or wrong-kind source value.
pub(crate) fn field_ref<'a>(
    derived: &'a seikika_derive::Derived,
    kind: &seikika_model::manifest::Kind,
    entity: &seikika_derive::Entity,
    name: &str,
    field: &seikika_model::manifest::Field,
) -> Option<&'a str> {
    if field.ty != "ref" || kind.relations.contains_key(name) {
        return None;
    }
    let id = seikika_model::extend::get(&entity.fields, name)?.as_str()?;
    let (id, target) = derived.entities.get_key_value(id)?;
    (field.to.as_deref() == Some(target.kind.as_str())).then_some(id.as_str())
}

/// References stored on the source, including its applied owner.
fn field_edges(
    s: &AppState,
    p: &Published,
    e: &seikika_derive::Entity,
    relation: Option<&str>,
) -> Vec<(Relation, String)> {
    let mut out = Vec::new();
    if let Some(kind) = s.manifest.kinds.iter().find(|k| k.name == e.kind) {
        for (name, f) in &kind.fields {
            if relation.is_none_or(|r| r == name)
                && let Some(target) = field_ref(&p.derived, kind, e, name, f)
            {
                out.push((Relation::Field(name.clone()), target.to_owned()));
            }
        }
        if relation.is_none_or(|r| r == "ownedBy")
            && let Some(owner) = e
                .fields
                .get("ownership")
                .and_then(|o| o.get("owner"))
                .and_then(Value::as_str)
            && !kind.relations.contains_key("ownedBy")
        {
            out.push((Relation::AppliedOwner, owner.to_owned()));
        }
        if kind.name == "Group" && relation.is_none_or(|r| r == "members") {
            let members = members_of(p, e);
            out.extend(members.map(|user| (Relation::Field("members".into()), user)));
        }
    }
    out
}

/// The people in the catalog whom a group lists. `members` holds logins, so it is no `ref` field.
fn members_of<'a>(
    p: &'a Published,
    group: &'a seikika_derive::Entity,
) -> impl Iterator<Item = String> + 'a {
    let logins = group.fields.get("members").and_then(Value::as_array);
    logins
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|login| format!("user:{login}"))
        .filter(|id| p.derived.entities.contains_key(id))
}

/// Keep declared sources first for the capped entity view. Only the incoming
/// direction excludes implicit self-links.
fn incoming_many(
    s: &AppState,
    p: &Published,
    ids: &BTreeSet<&str>,
    relation: Option<&str>,
    incoming_kind: Incoming,
) -> Neighbors {
    let mut incoming = Neighbors::new();
    for &id in ids {
        let links = incoming.entry(id.to_owned()).or_default();
        if let Some(entity) = p.derived.entities.get(id) {
            for (rel, sources) in &entity.inbound {
                if relation.is_some_and(|r| r != rel) {
                    continue;
                }
                links.extend(
                    sources
                        .iter()
                        .map(|src| (Relation::Declared(rel.clone()), src.clone())),
                );
            }
        }
    }
    if let Incoming::Declared = incoming_kind {
        return incoming;
    }
    let sources = p.by_field.relations.field_sources.get_or_init(|| {
        let mut index = Neighbors::new();
        for (source, entity) in &p.derived.entities {
            for (rel, target) in field_edges(s, p, entity, None) {
                if source != &target {
                    index.entry(target).or_default().push((rel, source.clone()));
                }
            }
        }
        index
    });
    for (id, links) in &mut incoming {
        links.extend(matching(sources, id, relation));
    }
    incoming
}

/// Query of `GET /v1/entities/{id}/graph`.
#[derive(Deserialize)]
pub struct GraphQuery {
    pub(crate) relation: Option<String>,
    pub(crate) direction: Option<String>,
    pub(crate) depth: Option<usize>,
}

/// `GET /v1/entities/{id}/graph` — neighbours up to `depth` (1–3), only what the caller may see.
pub async fn graph(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<GraphQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::GRAPH,
        json!({"id":id,"relation":q.relation,"direction":q.direction,"depth":q.depth}),
    )
    .await
}

#[derive(async_graphql::SimpleObject)]
pub(crate) struct Graph {
    snapshot: String,
    root: String,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(async_graphql::SimpleObject)]
struct Node {
    id: String,
    kind: String,
    title: Option<String>,
}

#[derive(async_graphql::SimpleObject)]
struct Edge {
    from: String,
    relation: String,
    to: String,
}

pub(crate) async fn graph_data(read: Entity, q: GraphQuery) -> Result<Graph, Response> {
    let Entity {
        state: s,
        id,
        caller,
        snapshot: p,
        ..
    } = read;
    let dir = q.direction.as_deref().unwrap_or("both");
    let depth = q.depth.unwrap_or(1).clamp(1, 3);
    let (seen, mut edges) = graph_candidates(&s, &p, &id, dir, depth, q.relation.as_deref());
    let vis = visibilities(&s, &caller, &seen).await?;
    edges.retain(|(from, relation, to)| {
        p.derived.entities.contains_key(to)
            && readable_edge(&s, &p, &caller, &vis, from, relation, to)
    });
    let (reachable, readable_edges) = reachable_graph(&id, dir, depth, &edges);
    let nodes = reachable
        .iter()
        .map(|id| {
            let entity = &p.derived.entities[*id];
            let titles = ["title", "displayName", "name"];
            let fields = s.visible_fields(&p, &caller, id, vis[*id], Some(&titles));
            let title = fields
                .as_ref()
                .and_then(|fields| titles.iter().find_map(|name| fields.get(*name)?.as_str()));
            Node {
                id: (*id).to_owned(),
                kind: entity.kind.clone(),
                title: title.map(str::to_owned),
            }
        })
        .collect();
    let edges = readable_edges
        .into_iter()
        .map(|(a, r, b)| Edge {
            from: a.to_owned(),
            relation: r.to_owned(),
            to: b.to_owned(),
        })
        .collect();
    Ok(Graph {
        snapshot: p.snapshot_id.clone(),
        root: id,
        nodes,
        edges,
    })
}

type GraphEdge = (String, Relation, String);
type VisibleEdge<'a> = (&'a str, &'a str, &'a str);

/// Expand a depth at a time using the snapshot's lookups. The caller's
/// visibility and reachability are checked against these candidates.
fn graph_candidates(
    s: &AppState,
    p: &Published,
    root: &str,
    direction: &str,
    depth: usize,
    relation: Option<&str>,
) -> (BTreeSet<String>, BTreeSet<GraphEdge>) {
    let mut edges = BTreeSet::new();
    let mut seen = BTreeSet::from([root.to_owned()]);
    let mut frontier = vec![root.to_owned()];
    for _ in 0..depth {
        if frontier.is_empty() {
            break;
        }
        let ids = frontier.iter().map(String::as_str).collect();
        let mut next = Vec::new();
        let mut add = |from: &str, rel: Relation, to: &str, other: &str| {
            edges.insert((from.to_owned(), rel, to.to_owned()));
            if seen.insert(other.to_owned()) {
                next.push(other.to_owned());
            }
        };
        if direction != "in" {
            for (source, links) in outgoing_many(s, p, &ids, relation) {
                for (rel, target) in links {
                    add(&source, rel, &target, &target);
                }
            }
        }
        if direction != "out" {
            for (target, links) in incoming_many(s, p, &ids, relation, Incoming::WithFields) {
                for (rel, source) in links {
                    add(&source, rel, &target, &source);
                }
            }
        }
        frontier = next;
    }
    (seen, edges)
}

/// A visible endpoint reached only through a protected edge must stay off the graph.
fn reachable_graph<'a>(
    root: &'a str,
    direction: &str,
    depth: usize,
    edges: &'a BTreeSet<GraphEdge>,
) -> (BTreeSet<&'a str>, BTreeSet<VisibleEdge<'a>>) {
    let mut reached = BTreeSet::from([root]);
    let mut frontier = reached.clone();
    let mut readable = BTreeSet::new();
    for _ in 0..depth {
        let mut next = BTreeSet::new();
        for (from, relation, to) in edges {
            let neighbor = match (
                direction != "in" && frontier.contains(from.as_str()),
                direction != "out" && frontier.contains(to.as_str()),
            ) {
                (true, _) => to.as_str(),
                (_, true) => from.as_str(),
                _ => continue,
            };
            readable.insert((from.as_str(), relation.name(), to.as_str()));
            if reached.insert(neighbor) {
                next.insert(neighbor);
            }
        }
        frontier = next;
    }
    (reached, readable)
}

/// Query of `GET /v1/entities/{id}/explain`: one field or one rule.
#[derive(Deserialize)]
pub struct ExplainQuery {
    pub(crate) field: Option<String>,
    pub(crate) rule: Option<String>,
}

/// Field names a CEL expression reads from `entity` (`entity.<name>`).
fn fields_read(expr: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = expr;
    while let Some(i) = rest.find("entity.") {
        let tail = &rest[i + 7..];
        let name: String = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            out.insert(name);
        }
        rest = tail;
    }
    out
}

/// `GET /v1/entities/{id}/explain?field=|rule=<scorecard>/<rule>` — why a value is what it is.
pub async fn explain(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<ExplainQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::EXPLAIN,
        json!({"id":id,"field":q.field,"rule":q.rule}),
    )
    .await
}

#[expect(
    clippy::result_large_err,
    reason = "preserve the HTTP status, body and headers for REST callers"
)]
pub(crate) fn explanation(read: &Entity, q: ExplainQuery) -> Result<Value, Response> {
    let id = read.id.clone();
    let s = &read.state;
    let Some(shaped) = read.shaped(None) else {
        return Err(missing_entity(&id));
    };
    let p = &read.snapshot;
    let e = &p.derived.entities[&id];
    let kind = s.manifest.kinds.iter().find(|k| k.name == e.kind).unwrap();
    if let Some(field) = &q.field {
        let Some(spec) = kind.fields.get(field) else {
            return Err(problem(
                StatusCode::NOT_FOUND,
                "not-found",
                format!("{} has no field {field}", e.kind),
            ));
        };
        let mut body = json!({"entity": id, "field": field, "snapshot": p.snapshot_id,
            "value": shaped["fields"].get(field), "source": e.provenance.get(field),
            "precedence": kind.sources.fields.get(field).unwrap_or(&kind.sources.default)});
        if let Some(c) = &spec.computed {
            body["computed"] = json!(c);
        }
        if let Some(t) = crate::connectors::source_confinement(s, e.provenance.get(field)) {
            body["sourceConfinement"] = json!(t);
        }
        // The evidence quotes the field, the claim and the rules, so it is for who may read all three.
        let quoted = |a: &seikika_model::manifest::Authority| {
            [field, &a.claim, &a.rules].iter().all(|name| {
                let guard = Guard::field(kind.fields.get(*name));
                read.visibility.allows(&read.caller.reader, guard)
            })
        };
        if let Some(a) = spec.authority.as_ref().filter(|a| quoted(a)) {
            body["authority"] = ownership_evidence(e, field, a);
        }
        return Ok(body);
    }
    if let Some(rule) = &q.rule {
        return rule_explanation(read, rule, &shaped);
    }
    Err(problem(
        StatusCode::BAD_REQUEST,
        "bad-request",
        "pass field= or rule=<scorecard>/<rule>",
    ))
}

fn ownership_evidence(
    e: &seikika_derive::Entity,
    field: &str,
    a: &seikika_model::manifest::Authority,
) -> Value {
    // Ownership evidence (D17): the claim, the CODEOWNERS rules for the path, and the rule.
    let owners = seikika_derive::codeowners_for(e.fields.get(&a.rules), &a.path);
    let status = e
        .fields
        .get(field)
        .and_then(|v| v.get("status"))
        .and_then(Value::as_str)
        .unwrap_or("none");
    let claim = e.fields.get(&a.claim);
    let why = match status {
        "verified" => format!(
            "the claim {} is backed by CODEOWNERS for {} ({})",
            claim.unwrap_or(&Value::Null),
            a.path,
            owners.join(" ")
        ),
        "unverified" => format!(
            "the claim {} is not applied: CODEOWNERS for {} names {}, not the claimed team",
            claim.unwrap_or(&Value::Null),
            a.path,
            if owners.is_empty() {
                "nobody".into()
            } else {
                owners.join(" ")
            }
        ),
        "inferred" => format!(
            "no catalog-info claim; CODEOWNERS for {} names exactly one team ({})",
            a.path,
            owners.join(" ")
        ),
        _ => format!(
            "no catalog-info claim and no single CODEOWNERS team for {}",
            a.path
        ),
    };
    let fix = match status {
        "verified" => Value::Null,
        "unverified" => json!(format!(
            "Make the claimed team a code owner of {} in CODEOWNERS, or change spec.owner to a team that is",
            a.path
        )),
        _ => json!(format!(
            "Add {} with spec.owner, and make that team a code owner of the file",
            a.path
        )),
    };
    json!({"type": a.ty, "status": status, "claim": claim, "codeowners_for_path": owners,
           "path": a.path, "explanation": why, "fix": fix})
}

#[expect(
    clippy::result_large_err,
    reason = "preserve the HTTP status, body and headers for REST callers"
)]
fn rule_explanation(read: &Entity, rule: &str, shaped: &Value) -> Result<Value, Response> {
    let id = &read.id;
    let s = &read.state;
    let p = &read.snapshot;
    let (card, rname) = rule.split_once('/').unwrap_or((rule, ""));
    let Some(sc) = s.manifest.scorecards.iter().find(|x| x.name == card) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no scorecard {card}"),
        ));
    };
    let Some(r) = sc.rules.iter().find(|x| x.name == rname) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("{card} has no rule {rname}"),
        ));
    };
    let scores = read.scores();
    let outcome = &scores
        .get(card)
        .map(|c| c["rules"].clone())
        .unwrap_or(Value::Null);
    let hidden = outcome.get("redacted").is_some();
    let observed: BTreeMap<String, Value> = if hidden {
        BTreeMap::new()
    } else {
        fields_read(&r.check)
            .into_iter()
            .map(|f| {
                (
                    f.clone(),
                    shaped["fields"].get(&f).cloned().unwrap_or(Value::Null),
                )
            })
            .collect()
    };
    Ok(
        json!({"entity": id, "scorecard": card, "rule": rname, "snapshot": p.snapshot_id,
            "level": r.level, "check": r.check, "fix": r.fix,
            "outcome": if hidden { outcome.clone() } else { outcome[rname]["outcome"].clone() },
            "evidence": if hidden { Value::Null } else { outcome[rname].get("evidence").cloned().unwrap_or(Value::Null) },
            "observed": observed}),
    )
}

/// Query of an action input's options: the entity and a search string.
#[derive(Deserialize)]
pub struct OptionsQuery {
    pub(crate) entity: String,
    pub(crate) q: Option<String>,
}

/// `GET /v1/actions/{name}/options/{input}?entity=&q=` — per-entity options (enumFrom).
pub async fn options(
    State(s): S,
    headers: HeaderMap,
    Path((name, input)): Path<(String, String)>,
    Query(q): Query<OptionsQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::OPTIONS,
        json!({"name":name,"input":input,"entity":q.entity,"q":q.q}),
    )
    .await
}

pub(crate) async fn options_data(
    read: &Read,
    name: String,
    input: String,
    q: OptionsQuery,
) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let Some(action) = s.manifest.actions.iter().find(|a| a.name == name) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no action {name}"),
        ));
    };
    if !s
        .visibility(caller, &[q.entity.as_str()])
        .await
        .map(|v| v[0].view)
        .unwrap_or(false)
        || !p.derived.entities.contains_key(&q.entity)
    {
        return Err(missing_entity(&q.entity));
    }
    let allowed = s
        .allowed(caller, &action.permission, &q.entity)
        .await
        .unwrap_or(false);
    let needle = q.q.as_deref().map(str::to_lowercase);
    let opts: Vec<Value> = p
        .derived
        .options
        .get(&name)
        .and_then(|i| i.get(&input))
        .and_then(|e| e.get(&q.entity))
        .into_iter()
        .flatten()
        .filter(|o| needle.as_ref().is_none_or(|n| o.to_lowercase().contains(n)))
        .map(|o| {
            let policy = s.manifest.policies.values().find_map(|v| v.get(o.as_str()));
            json!({"value": o, "label": o, "steward": policy.and_then(|v| v.get("steward")),
                   "permissions": policy.and_then(|v| v.get("permissions"))})
        })
        .collect();
    Ok(
        json!({"action": name, "input": input, "entity": q.entity, "snapshot": p.snapshot_id, "allowed": allowed,
                "disabled_reason": if allowed { Value::Null } else { json!(format!("you lack `{}`", action.permission)) },
                "options": opts}),
    )
}

#[derive(serde::Serialize, async_graphql::SimpleObject)]
pub(crate) struct Freshness {
    connector: String,
    kind: String,
    last_read: Option<String>,
    problem: Option<&'static str>,
}

pub(crate) fn connector_freshness(s: &AppState, p: &Published, id: &str) -> Vec<Freshness> {
    let mut seen = BTreeSet::new();
    p.derived.entities[id]
        .records
        .iter()
        .filter(|(c, k, _)| seen.insert((c.clone(), k.clone())))
        .map(|(c, k, _)| {
            let last = s.hub.last_read(c, k).map(seikika_connect::hub::rfc3339);
            // Only the outcome: what went wrong can name what the reader may not see.
            let problem = s
                .hub
                .read(|h| h.failed_read(c, k).map(|f| f.status.as_str()));
            Freshness {
                connector: c.clone(),
                kind: k.clone(),
                last_read: last,
                problem,
            }
        })
        .collect()
}

#[derive(serde::Serialize, async_graphql::SimpleObject)]
pub(crate) struct ActionOffer {
    name: String,
    description: String,
    permission: String,
    allowed: bool,
}

pub(crate) async fn action_offers(
    s: &AppState,
    caller: &Caller,
    id: &str,
    kind: &str,
) -> Vec<ActionOffer> {
    let mut offers = Vec::new();
    for a in s.manifest.actions.iter().filter(|a| a.kind == kind) {
        offers.push(ActionOffer {
            name: a.name.clone(),
            description: a.description.clone(),
            permission: a.permission.clone(),
            allowed: s.allowed(caller, &a.permission, id).await.unwrap_or(false),
        });
    }
    offers
}

pub(crate) async fn can_refresh(
    s: &Arc<AppState>,
    p: &Arc<Published>,
    caller: &Caller,
    id: &str,
    vis: Visibility,
) -> Result<bool, Response> {
    Ok(crate::connectors::may_refresh(s, caller, id).await?
        && !crate::connectors::refreshable(s, p, caller, id, &p.derived.entities[id], vis)
            .is_empty())
}

/// `GET /v1/views/entity/{id}` — the full page, or just the live controls with `?view=tools`.
pub async fn view_entity(
    State(s): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    if crate::public_catalog::guest(&s, &headers) {
        return crate::public_catalog::entity(&s, &id, false);
    }
    let document = if query.get("view").is_some_and(|view| view == "tools") {
        documents::ENTITY_TOOLS
    } else {
        documents::ENTITY_PAGE
    };
    graphql::rest(s, headers, None, document, json!({"id":id})).await
}

pub(crate) fn viewer(c: &Caller) -> Value {
    json!({"user": c.user, "admin": c.reader.admin, "method": c.method})
}

/// Selects the public catalog projection before loading the signed-in home view.
#[derive(Deserialize)]
pub struct HomeQuery {
    #[serde(default)]
    public_catalog: bool,
}

/// `GET /v1/views/home` — my teams, what they own, failing rules, and kinds to browse.
pub async fn view_home(
    State(s): S,
    headers: HeaderMap,
    Query(query): Query<HomeQuery>,
) -> Response {
    let guest = crate::public_catalog::guest(&s, &headers);
    if query.public_catalog {
        return if guest {
            crate::report::guest_view(&s, headers.get(header::IF_NONE_MATCH))
                .unwrap_or_else(|| crate::public_catalog::report(&s))
        } else {
            StatusCode::NO_CONTENT.into_response()
        };
    }
    if guest {
        return crate::public_catalog::home(&s);
    }
    graphql::rest(s, headers, None, documents::HOME, Value::Null).await
}

/// The oldest last full read among several sources: how current a page over them is. Nothing when
/// one was never read in full, because no time would then be true for all of them.
fn oldest_read(reads: Vec<Option<String>>) -> Option<String> {
    let reads: Option<Vec<String>> = reads.into_iter().collect();
    reads?.into_iter().min()
}

#[derive(async_graphql::SimpleObject)]
pub(crate) struct Home {
    snapshot: String,
    viewer: Value,
    portal: Value,
    teams: Vec<String>,
    owned: Vec<Value>,
    read_at: Option<String>,
    kinds: Value,
    scorecards: Vec<Value>,
    campaigns: Vec<Value>,
}

pub(crate) async fn home_data(
    read: &Read,
    selection: async_graphql::Lookahead<'_>,
) -> Result<Home, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let login = caller.user.trim_start_matches("user:");
    let teams: Vec<String> = p
        .derived
        .entities
        .iter()
        .filter(|(_, e)| {
            e.fields
                .get("members")
                .and_then(Value::as_array)
                .is_some_and(|m| m.iter().any(|x| x == login))
        })
        .map(|(id, _)| id.clone())
        .collect();
    let owned: BTreeSet<&str> = teams
        .iter()
        .flat_map(|team| p.by_field.owned_by(&p.derived, team))
        .map(String::as_str)
        .collect();
    let ids: Vec<&str> = owned.into_iter().collect();
    let vis = s.visibility(caller, &ids).await?;
    let mut items = Vec::new();
    let mut reads = Vec::new();
    let owned = ids.iter().zip(vis);
    for (id, v) in owned.filter(|(id, v)| owner_is_visible(s, p, caller, id, *v)) {
        reads.extend(
            connector_freshness(s, p, id)
                .into_iter()
                .map(|f| f.last_read),
        );
        let scores = s.shape_scores(p, caller, id, v);
        let failing: Vec<String> = scores
            .iter()
            .flat_map(|(card, sc)| {
                sc["rules"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, r)| r["outcome"] == "fail")
                    .map(move |(r, _)| format!("{card}/{r}"))
            })
            .collect();
        let levels: BTreeMap<&String, &Value> =
            scores.iter().map(|(k, v)| (k, &v["level"])).collect();
        items.push(json!({"id": id, "kind": p.derived.entities[*id].kind, "levels": levels, "failing": failing}));
    }
    let kinds = if selection.field("kinds").exists() {
        json!(visible_kinds(s, p, caller).await?)
    } else {
        Value::Null
    };
    let scorecards = if selection.field("scorecards").exists() {
        home_scorecards(s)
    } else {
        Vec::new()
    };
    let campaigns = if selection.field("campaigns").exists() {
        home_campaigns(s, p)
    } else {
        Vec::new()
    };
    Ok(Home {
        snapshot: p.snapshot_id.clone(),
        viewer: viewer(caller),
        portal: json!(s.manifest.portal),
        teams,
        owned: items,
        read_at: oldest_read(reads),
        kinds,
        scorecards,
        campaigns,
    })
}

fn home_scorecards(s: &AppState) -> Vec<Value> {
    s.manifest
        .scorecards
        .iter()
        .map(|sc| {
            crate::report::with_scorecard_target(
                &s.manifest,
                sc,
                json!({"name":sc.name,"kind":sc.kind}),
            )
        })
        .collect()
}

/// How many entities of each kind `caller` may see.
async fn visible_kinds<'a>(
    s: &AppState,
    p: &'a Published,
    caller: &Caller,
) -> Result<BTreeMap<&'a str, usize>, Response> {
    let ids: Vec<&str> = p.derived.entities.keys().map(String::as_str).collect();
    let seen = s.visibility(caller, &ids).await?;
    let mut kinds = BTreeMap::new();
    for (e, _) in p
        .derived
        .entities
        .values()
        .zip(seen)
        .filter(|(_, v)| v.view)
    {
        *kinds.entry(e.kind.as_str()).or_default() += 1;
    }
    Ok(kinds)
}

fn home_campaigns(s: &AppState, p: &Published) -> Vec<Value> {
    s.manifest
        .campaigns
        .iter()
        .filter_map(|c| {
            let pr = p.derived.campaigns.get(&c.name)?;
            Some(json!({
                "name": c.name,
                "title": c.title,
                "status": pr.status,
                "percent": pr.percent,
                "targetPercent": pr.target_percent,
                "onTarget": pr.on_target,
            }))
        })
        .collect()
}

/// `GET /v1/views/scorecard/{name}` — level distribution and worst rules over visible entities.
pub async fn view_scorecard(State(s): S, headers: HeaderMap, Path(name): Path<String>) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::SCORECARD_VIEW,
        json!({"name":name}),
    )
    .await
}

pub(crate) async fn view_scorecard_data(read: &Read, name: String) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let Some(sc) = s.manifest.scorecards.iter().find(|x| x.name == name) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no scorecard {name}"),
        ));
    };
    let rows = visible_rows(s, p, caller, &name).await?;
    let mut by_level: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut fails: BTreeMap<String, usize> = BTreeMap::new();
    // Entities whose results this reader may not see, for each rule: without them, the rest reads as
    // passing. `rules` is redacted only where the reader may already see that the entity is scored
    // (`shape_score`), so the count tells nothing new.
    let mut hidden: BTreeMap<String, usize> = BTreeMap::new();
    for (id, score, v) in rows {
        let card = shape_score(&p.derived, caller, id, v, sc, score);
        by_level.entry(level_name(&card)).or_default().push(id);
        let rules = card["rules"].as_object();
        if rules.is_some_and(|m| m.contains_key("redacted")) {
            for rule in &sc.rules {
                *hidden.entry(rule.name.clone()).or_default() += 1;
            }
            continue;
        }
        for (r, o) in rules.into_iter().flatten() {
            if o["outcome"] == "fail" {
                *fails.entry(r.clone()).or_default() += 1;
            }
        }
    }
    Ok(
        json!({"snapshot": p.snapshot_id, "scorecard": sc, "by_level": by_level, "failing_rules": fails, "hidden_rules": hidden}),
    )
}

/// `GET /v1/scorecards` — every scorecard with its kind, levels and level counts over the entities
/// the caller may see.
pub async fn scorecards(State(s): S, headers: HeaderMap) -> Response {
    graphql::rest(s, headers, None, documents::SCORECARDS, Value::Null).await
}

pub(crate) async fn scorecards_data(read: &Read) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let mut out = Vec::new();
    for sc in &s.manifest.scorecards {
        let rows = visible_rows(s, p, caller, &sc.name).await?;
        let mut by_level: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, score, vis) in rows {
            let level = vis
                .score_level(&caller.reader, sc, score)
                .unwrap_or("hidden");
            *by_level.entry(level).or_default() += 1;
        }
        out.push(crate::report::with_scorecard_target(&s.manifest, sc, json!({"name": sc.name, "kind": sc.kind, "owner": sc.owner, "levels": sc.levels,
                        "rules": sc.rules.iter().map(|r| json!({"name": r.name, "level": r.level})).collect::<Vec<_>>(),
                        "by_level": by_level})));
    }
    Ok(json!({"snapshot": p.snapshot_id, "scorecards": out}))
}

/// Query of `GET /v1/scorecards/{name}`: filters on one rule's outcome or on a level.
#[derive(Deserialize)]
pub struct ResultsQuery {
    /// Explain whether this entity is eligible and why.
    pub(crate) entity: Option<String>,
    /// Only entities where this rule has `outcome` (default `fail` when a rule is given).
    pub(crate) rule: Option<String>,
    pub(crate) outcome: Option<String>,
    /// Only entities at this level (`none`, `skipped`, or a scorecard level).
    pub(crate) level: Option<String>,
}

/// `GET /v1/scorecards/{name}?rule=&outcome=&level=` — one row per visible entity: its level, the
/// rules it fails and their evidence. Answers "which entities fail rule X, and why" in one call.
pub async fn scorecard_results(
    State(s): S,
    headers: HeaderMap,
    Path(name): Path<String>,
    Query(q): Query<ResultsQuery>,
) -> Response {
    graphql::rest(
        s,
        headers,
        None,
        documents::SCORECARD,
        json!({"name":name,"entity":q.entity,"rule":q.rule,"outcome":q.outcome,"level":q.level}),
    )
    .await
}

pub(crate) async fn scorecard_results_data(
    read: &Read,
    name: String,
    q: ResultsQuery,
) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let Some(sc) = s.manifest.scorecards.iter().find(|x| x.name == name) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no scorecard {name}"),
        ));
    };
    if let Some(id) = &q.entity {
        if q.rule.is_some() || q.level.is_some() || q.outcome.is_some() {
            return Err(problem(
                StatusCode::BAD_REQUEST,
                "invalid-filter",
                "use entity separately from rule, outcome and level",
            ));
        }
        return eligibility::explain(s, p, caller, sc, id).await;
    }
    if let Some(r) = &q.rule
        && !sc.rules.iter().any(|x| &x.name == r)
    {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("{name} has no rule {r}"),
        ));
    }
    let rows = visible_rows(s, p, caller, &name).await?;
    let want = q.outcome.as_deref().unwrap_or("fail");
    let mut out = Vec::new();
    let mut by_level: BTreeMap<String, usize> = BTreeMap::new();
    for (id, score, vis) in rows {
        let card = shape_score(&p.derived, caller, id, vis, sc, score);
        let level = level_name(&card);
        if q.level.as_deref().is_some_and(|l| l != level) {
            continue;
        }
        let rules = card["rules"].as_object();
        if let Some(r) = &q.rule {
            let outcome = rules.and_then(|m| m.get(r)).map(|o| o["outcome"].clone());
            if outcome != Some(json!(want)) {
                continue;
            }
        }
        *by_level.entry(level.clone()).or_default() += 1;
        let failing: BTreeMap<&String, &Value> = rules
            .into_iter()
            .flatten()
            .filter(|(_, o)| o["outcome"] != "pass")
            .collect();
        let hidden = card["rules"].get("redacted").is_some();
        out.push(json!({"id": id, "level": card["level"],
                        "failing": if hidden { card["rules"].clone() } else { json!(failing) }}));
    }
    Ok(crate::report::with_scorecard_target(
        &s.manifest,
        sc,
        json!({"snapshot": p.snapshot_id, "scorecard": name, "kind": sc.kind, "levels": sc.levels,
                "filter": {"rule": q.rule, "outcome": q.rule.as_ref().map(|_| want), "level": q.level},
                "count": out.len(), "by_level": by_level, "entities": out}),
    ))
}

/// `GET /v1/campaigns` — every campaign with progress over entities the caller may see.
pub async fn campaigns(State(s): S, headers: HeaderMap) -> Response {
    graphql::rest(s, headers, None, documents::CAMPAIGNS, Value::Null).await
}

pub(crate) async fn campaigns_data(read: &Read) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let mut out = Vec::new();
    for c in &s.manifest.campaigns {
        let row = campaign_row(s, p, caller, c).await?;
        out.push(row);
    }
    Ok(json!({"snapshot": p.snapshot_id, "campaigns": out}))
}

/// `GET /v1/campaigns/{name}` — one campaign's progress and per-entity gaps the caller may see.
pub async fn campaign_results(
    State(s): S,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Response {
    graphql::rest(s, headers, None, documents::CAMPAIGN, json!({"name":name})).await
}

pub(crate) async fn campaign_results_data(read: &Read, name: String) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    let Some(c) = s.manifest.campaigns.iter().find(|x| x.name == name) else {
        return Err(problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no campaign {name}"),
        ));
    };
    match campaign_row(s, p, caller, c).await {
        Ok(row) => Ok(json!({"snapshot": p.snapshot_id, "campaign": row})),
        Err(r) => Err(r),
    }
}

/// `GET /v1/views/campaign/{name}` — composite campaign page for the minimal UI.
pub async fn view_campaign(State(s): S, headers: HeaderMap, Path(name): Path<String>) -> Response {
    campaign_results(State(s), headers, Path(name)).await
}

async fn campaign_row(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    c: &seikika_model::manifest::Campaign,
) -> Result<Value, Response> {
    let progress = p.derived.campaigns.get(&c.name);
    let ids: Vec<&str> = progress
        .map(|pr| pr.entities.keys().map(String::as_str).collect())
        .unwrap_or_default();
    let vis = s.visibility(caller, &ids).await?;
    let mut meeting = 0usize;
    let mut in_scope = 0usize;
    let mut entities = Vec::new();
    for (id, v) in ids.iter().zip(vis) {
        if !reads_campaign(&s.manifest, c, v, &caller.reader) {
            continue;
        }
        in_scope += 1;
        let ent = progress.and_then(|pr| pr.entities.get(*id));
        let ok = ent.is_some_and(|e| e.meeting);
        if ok {
            meeting += 1;
        }
        entities.push(json!({
            "id": id,
            "meeting": ok,
            "gaps": ent.map(|e| &e.gaps).cloned().unwrap_or_default(),
        }));
    }
    let target = c.target_percent();
    let percent = (meeting * 100).checked_div(in_scope).unwrap_or(0) as u8;
    let milestones = progress.map(|progress| {
        let mut milestones = progress.milestones.clone();
        if in_scope != progress.in_scope {
            for milestone in &mut milestones {
                milestone.met = in_scope > 0
                    && 100 * meeting >= in_scope * usize::from(milestone.target_percent);
            }
        }
        milestones
    });
    Ok(json!({
        "name": c.name,
        "title": c.title,
        "track": c.track,
        "owner": c.owner,
        "description": c.description,
        "start": c.start,
        "end": c.end,
        "targetPercent": target,
        "includes": c.includes.iter().map(|i| json!({
            "scorecard": i.scorecard,
            "atLeast": i.at_least,
            "rules": i.rules,
        })).collect::<Vec<_>>(),
        "status": progress.map(|pr| pr.status.as_str()).unwrap_or("active"),
        "inScope": in_scope,
        "meeting": meeting,
        "percent": percent,
        "onTarget": in_scope > 0 && percent >= target,
        "milestones": milestones,
        "entities": entities,
    }))
}

/// Whether campaign eligibility and each included gap may be disclosed for one entity.
pub(crate) fn reads_campaign(
    manifest: &seikika_model::Manifest,
    campaign: &seikika_model::manifest::Campaign,
    visibility: Visibility,
    reader: &Reader,
) -> bool {
    visibility.view
        && campaign.includes.iter().all(|include| {
            manifest
                .scorecards
                .iter()
                .find(|card| card.name == include.scorecard)
                .is_some_and(|card| {
                    visibility.allows(reader, Guard::score(card, "summary"))
                        && (include.rules.is_empty()
                            || visibility.allows(reader, Guard::score(card, "details")))
                })
        })
}

/// Select one scorecard in entity ID order. Each reader shapes only the parts it uses.
async fn visible_rows<'a>(
    s: &AppState,
    p: &'a Published,
    caller: &Caller,
    name: &str,
) -> Result<impl Iterator<Item = (&'a str, &'a seikika_derive::Score, Visibility)>, Response> {
    let rows = p.derived.scores.get(name).into_iter().flatten();
    let ids: Vec<&str> = rows.clone().map(|(id, _)| id.as_str()).collect();
    let vis = s.visibility(caller, &ids).await?;
    Ok(rows
        .zip(vis)
        .filter_map(|((id, score), v)| v.view.then_some((id.as_str(), score, v))))
}

fn level_name(card: &Value) -> String {
    card["level"].as_str().unwrap_or("hidden").to_owned()
}

/// `GET /v1/views/ops` — operator page: snapshot, connectors, pending commands, diagnostics.
pub async fn view_ops(State(s): S, headers: HeaderMap) -> Response {
    graphql::rest(s, headers, None, documents::OPS, Value::Null).await
}

pub(crate) async fn view_ops_data(read: &Read) -> Result<Value, Response> {
    let s = &read.state;
    let p = &read.snapshot;
    let caller = &read.caller;
    if !caller.reader.admin {
        return Err(problem(
            StatusCode::FORBIDDEN,
            "forbidden",
            format!("{} is not a portal admin", caller.user),
        ));
    }
    let unverified: Vec<&String> = p
        .derived
        .entities
        .iter()
        .filter(|(_, e)| {
            e.fields
                .get("ownership")
                .and_then(|o| o.get("status"))
                .is_some_and(|st| st == "unverified")
        })
        .map(|(id, _)| id)
        .collect();
    let regs = s.hub.registrations();
    let connectors: Vec<Value> = s
        .manifest
        .connectors
        .iter()
        .map(|c| {
            let last: BTreeMap<&String, Value> =
                c.records.iter().filter(|k| !only_live(k, regs.get(&c.name))).map(|k| (k, json!(s.hub.last_read(&c.name, k).map(seikika_connect::hub::rfc3339)))).collect();
            json!({"name": c.name, "runtime": c.runtime, "registered": regs.get(&c.name).map(|r| seikika_connect::hub::rfc3339(r.at)), "last_read": last,
                "failed_reads": failed_reads(s, c),
                "held_removals": crate::resync::held(s, c),
                "not_started": s.not_started.lock().unwrap().get(&c.name).map(|(message, at)| json!({"message": message, "at": seikika_connect::hub::rfc3339(*at)})),
                "warnings": s.warnings_of(&c.name)})
        })
        .collect();
    Ok(
        json!({"snapshot": p.snapshot_id, "input_version": p.input_version, "recompute_ms": p.recompute.as_millis() as u64,
                "connectors": connectors, "pending_commands": s.hub.pending(),
                "notifications": crate::notifications::delivery_status(s).await,
                "diagnostics": p.derived.diagnostics, "unverified_ownership": unverified, "orphans": p.derived.orphans,
                "unlisted": unlisted(&s.manifest, &p.derived),
                "not_set_up": not_set_up(&s.manifest)}),
    )
}

/// Whether records of `kind` are only read when someone looks, so that no full read is missing.
fn only_live(kind: &str, registration: Option<&seikika_connect::hub::Registration>) -> bool {
    registration.is_some_and(|r| {
        let full = r.capabilities["resync"].as_array();
        !r.capabilities["reads"][kind].is_null()
            && !full.is_some_and(|kinds| kinds.iter().any(|k| k == kind))
    })
}

/// Failed reads of stored kinds, and of those that are read when someone looks.
fn failed_reads(s: &AppState, c: &seikika_model::manifest::Connector) -> Value {
    let mut failed = s.live.failed_reads(&c.name);
    if let Value::Object(stored) = crate::connectors::failed_reads(s, c) {
        failed.extend(stored);
    }
    Value::Object(failed)
}

/// What this portal could show beside every entity and has no rule for. An entity without pages looks
/// the same in both cases, so only this tells an operator that there is something to set up.
fn not_set_up(manifest: &seikika_model::Manifest) -> Vec<&'static str> {
    let documents = manifest.kinds.iter().any(|kind| !kind.documents.is_empty());
    [
        ("documentation", documents),
        ("tool-panels", !manifest.panels.is_empty()),
    ]
    .into_iter()
    .filter_map(|(what, present)| (!present).then_some(what))
    .collect()
}

/// The orphans by kind, with the connectors that may list a kind's items (`identityFrom`) and those
/// that only add facts to them. A kind is known by the id prefix that its listed items share.
fn unlisted(manifest: &seikika_model::Manifest, derived: &seikika_derive::Derived) -> Vec<Value> {
    let prefix = |id: &str| id.split_once(':').map_or(id, |(kind, _)| kind).to_owned();
    let mut kinds: BTreeMap<String, &str> = BTreeMap::new();
    for (id, entity) in &derived.entities {
        kinds.entry(prefix(id)).or_insert(&entity.kind);
    }
    let mut ids: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for id in &derived.orphans {
        ids.entry(prefix(id)).or_default().push(id);
    }
    let connector = |label: &str| label.strip_prefix("connector:").map(str::to_owned);
    ids.into_iter()
        .map(|(prefix, ids)| {
            let kind = kinds
                .get(&prefix)
                .and_then(|name| manifest.kinds.iter().find(|kind| kind.name == **name));
            let listed_by: BTreeSet<String> = kind
                .iter()
                .flat_map(|kind| &kind.identity_from)
                .filter_map(|label| connector(label))
                .collect();
            let facts_from: BTreeSet<String> = kind
                .iter()
                .flat_map(|kind| &kind.map)
                .filter_map(|rule| connector(&rule.source_label()))
                .filter(|name| !listed_by.contains(name))
                .collect();
            json!({"prefix": prefix, "kind": kind.map(|kind| &kind.name), "listed_by": listed_by, "facts_from": facts_from, "ids": ids})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::oldest_read;

    #[test]
    fn a_page_is_as_current_as_its_oldest_source() {
        let at = |time: &str| Some(time.to_owned());
        let (early, late) = (at("2026-12-26T09:00:00Z"), at("2026-12-26T12:00:00Z"));
        assert_eq!(oldest_read(vec![late.clone(), early.clone()]), early);
        assert_eq!(oldest_read(vec![late, None]), None, "one was never read");
        assert_eq!(oldest_read(vec![]), None);
    }
}
