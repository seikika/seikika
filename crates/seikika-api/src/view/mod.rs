//! The entity view model (`seikika.com/view/v1`): what the core knows about one entity, shaped
//! for any page, agent or terminal that shows it.
//!
//! The core decides who owns an entity, where its source lives, and what moves it up a level, so
//! every reader shows the same answer (D01M8YT5VTWYKZC6QMYJVC8XTW3,
//! [entity-pages.md](../../../../docs/design/entity-pages.md)). The report embeds the compact
//! facts per entity; `GET /v1/entities/{id}/view` and the MCP `entity_view` tool serve the whole
//! view as the caller may see it.

pub mod expressions;
pub mod federated;
mod markdown;
pub mod next;

pub use markdown::markdown;

use crate::report::is_peer;
use seikika_derive::{Derived, judged};
use seikika_model::Manifest;
use seikika_model::manifest::{Kind, Scorecard};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The view contract's `apiVersion`.
pub const API_VERSION: &str = "seikika.com/view/v1";

/// Who owns the entity, and where the answer came from: its `ownership` field, an `owner` field
/// that holds a group or user id, the kind's owner, or the portal's owner. Any other `owner` text
/// is not used: it often names something else, such as the organization that publishes a GitHub
/// Action. A catalog imported from Backstage has its owners in `owner`
/// (D01MAR9PRQCEN49DJ3R5G8EBKBF).
pub fn owner(m: &Manifest, kind: Option<&Kind>, fields: &Map<String, Value>) -> Value {
    if let Some(o) = fields.get("ownership") {
        if o.get("redacted").is_some() {
            return json!({"source": "ownership", "hidden": o});
        }
        if let Some(name) = o.get("owner").and_then(Value::as_str) {
            return json!({"owner": name, "status": o.get("status"), "source": "ownership"});
        }
    }
    if let Some(o) = fields.get("owner") {
        if o.get("redacted").is_some() {
            return json!({"source": "owner", "hidden": o});
        }
        if let Some(id) = o.as_str().filter(|id| principal(id)) {
            return json!({"owner": id, "source": "owner"});
        }
    }
    match kind.and_then(|k| k.owner.as_deref()) {
        Some(name) => json!({"owner": name, "source": "kind"}),
        None => json!({"owner": m.portal.owner, "source": "portal"}),
    }
}

/// Whether text is the id of a group or a user, whether or not the catalog has one by that id.
pub(crate) fn principal(id: &str) -> bool {
    let name = id
        .strip_prefix("group:")
        .or_else(|| id.strip_prefix("user:"));
    name.is_some_and(|name| !name.is_empty())
}

/// An absolute web address, or nothing: a view never carries a script or relative link.
fn web(url: &str) -> Option<&str> {
    (url.starts_with("https://") || url.starts_with("http://")).then_some(url)
}

/// Join a repository address, a branch and a path into a link to the file or directory.
fn blob(repo: &str, branch: &str, path: &str) -> String {
    let path = path.trim_start_matches("./").trim_start_matches('/');
    format!("{}/blob/{branch}/{path}", repo.trim_end_matches('/'))
}

/// The repository the portal's `repository` policy names, and its branch (`HEAD` when unset).
fn repository(m: &Manifest) -> Option<(&str, &str)> {
    let policy = m.policies.get("repository")?;
    let repo = policy.get("url").and_then(Value::as_str).and_then(web)?;
    let branch = policy
        .get("branch")
        .and_then(Value::as_str)
        .unwrap_or("HEAD");
    Some((repo, branch))
}

/// Where the entity's source lives: its `sourceUrl` field, its `repositoryUrl` (and `path`), or
/// its `path` inside the repository the portal's `repository` policy names.
pub fn location(m: &Manifest, fields: &Map<String, Value>) -> Option<Value> {
    let text = |k: &str| fields.get(k).and_then(Value::as_str);
    if let Some(url) = text("sourceUrl").and_then(web) {
        return Some(json!({"url": url, "from": "sourceUrl"}));
    }
    let path = text("path");
    if let Some(repo) = text("repositoryUrl").and_then(web) {
        let branch = text("branch").unwrap_or("HEAD");
        let url = path.map_or_else(|| repo.to_owned(), |p| blob(repo, branch, p));
        return Some(
            json!({"url": url, "repository": repo, "path": path, "from": "repositoryUrl"}),
        );
    }
    let (repo, branch) = repository(m)?;
    let path = path?;
    Some(
        json!({"url": blob(repo, branch, path), "repository": repo, "path": path, "from": "policy"}),
    )
}

/// The compact facts the report embeds per entity: owner, where the source is, and each
/// scorecard's next step unless it is `none`. The full view carries the rest; readers fall back to
/// their own rules for reports without these facts.
fn facts(m: &Manifest, d: &Derived, id: &str, kind: Option<&Kind>) -> Value {
    let e = &d.entities[id];
    let mut out = json!({"owner": owner(m, kind, &e.fields)});
    if let Some(at) = location(m, &e.fields) {
        out["location"] = json!({"url": at["url"], "from": at["from"]});
    }
    let none = BTreeMap::new();
    let next: Map<String, Value> = m
        .scorecards
        .iter()
        .filter(|sc| !is_peer(d, &sc.name, id))
        .filter_map(|sc| {
            let score = d.scores.get(&sc.name)?.get(id)?;
            let step = next::next_step(sc, &score.level, score.rules.as_ref().unwrap_or(&none));
            (step["state"] != "none").then(|| (sc.name.clone(), step))
        })
        .collect();
    if !next.is_empty() {
        out["next"] = Value::Object(next);
    }
    out
}

/// The compact view facts of every entity in a (possibly audience-restricted) derived state, with
/// the values of its page's display expressions as `blocks` when the kind's page has any.
pub fn report_views(m: &Manifest, d: &Derived) -> Map<String, Value> {
    let kinds: BTreeMap<&str, &Kind> = m.kinds.iter().map(|k| (k.name.as_str(), k)).collect();
    let programs: BTreeMap<&str, expressions::Program> = m
        .kinds
        .iter()
        .filter_map(|k| {
            Some((
                k.name.as_str(),
                expressions::Program::new(&page_for(Some(k)))?,
            ))
        })
        .collect();
    d.entities
        .iter()
        .map(|(id, e)| {
            let mut out = facts(m, d, id, kinds.get(e.kind.as_str()).copied());
            if let Some(program) = programs.get(e.kind.as_str()) {
                let levels = d
                    .scores
                    .iter()
                    .filter_map(|(card, rows)| Some((card.clone(), rows.get(id)?.level.clone())))
                    .collect();
                let next = out["next"].as_object().cloned().unwrap_or_default();
                let view = expression_view(&out["owner"], &out["location"], next);
                let subject = subject(m, d.entity_json(id).unwrap_or_default(), view, levels);
                out["blocks"] = Value::Object(program.evaluate(&subject));
            }
            (id.clone(), out)
        })
        .collect()
}

/// The `view` a page's expressions read, the same in the report, REST and MCP: `owner`,
/// `location` as `{url, from}`, and `next` by scorecard (empty when there is none).
fn expression_view(owner: &Value, location: &Value, next: Map<String, Value>) -> Value {
    let mut view = json!({"owner": owner, "next": next});
    if let Some(url) = location["url"].as_str() {
        view["location"] = json!({"url": url, "from": location["from"]});
    }
    view
}

/// What a page's expressions read about one entity: the entity, its view facts, its levels.
fn subject(
    m: &Manifest,
    entity: Value,
    view: Value,
    standings: BTreeMap<String, String>,
) -> expressions::Subject<'_> {
    let base = entity["path"].as_str().map(str::to_owned);
    expressions::Subject {
        entity,
        view,
        standings,
        repository: repository(m),
        base,
    }
}

/// The kind's display facts with their values, in the order the kind lists them.
fn display_facts(m: &Manifest, kind: Option<&Kind>, fields: &Map<String, Value>) -> Vec<Value> {
    use seikika_model::manifest::DisplayFact;
    let Some(kind) = kind else {
        return Vec::new();
    };
    let Some(display) = kind.display.as_ref().filter(|d| !d.facts.is_empty()) else {
        // Tier 0: the fields the kind's scorecards read.
        return seikika_model::page::inferred_facts(m, kind)
            .into_iter()
            .map(|field| json!({"field": field, "value": field_value(fields, &field)}))
            .collect();
    };
    display
        .facts
        .iter()
        .map(|f| match f {
            DisplayFact::Field(field) => json!({"field": field, "value": field_value(fields, field)}),
            DisplayFact::Labelled {
                field, label, unit, ..
            } => {
                json!({"field": field, "label": label, "unit": unit, "value": field_value(fields, field)})
            }
        })
        .collect()
}

/// A field's value, where an extension field (`ci.minutes`) is stored nested under its namespace.
fn field_value<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    fields.get(name).or_else(|| {
        let (ns, field) = name.split_once('.')?;
        fields.get(ns)?.get(field)
    })
}

/// Rule outcomes from a caller-shaped score (`{"rules": {name: {"outcome": ..}}}`).
fn outcomes(score: &Value) -> BTreeMap<String, String> {
    score["rules"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, r)| Some((name.clone(), r["outcome"].as_str()?.to_owned())))
        .collect()
}

/// One rule as the view shows it.
fn rule_row(
    sc: &Scorecard,
    judged: &BTreeSet<(String, String)>,
    name: &str,
    shaped: &Value,
) -> Value {
    let def = sc.rules.iter().find(|r| r.name == name);
    let basis = if judged.contains(&(sc.name.clone(), name.to_owned())) {
        "judged"
    } else {
        "measured"
    };
    json!({
        "name": name,
        "title": def.and_then(|r| r.title.as_deref()).map(str::trim),
        "level": def.map(|r| &r.level),
        "outcome": shaped["outcome"],
        "basis": basis,
        "fix": shaped["fix"],
        "evidence": shaped.get("evidence"),
    })
}

/// One scorecard's standing, from the caller-shaped score.
fn standing(sc: &Scorecard, judged: &BTreeSet<(String, String)>, score: &Value) -> Value {
    let mut out = json!({
        "scorecard": sc.name,
        "title": sc.title.as_deref().unwrap_or(&sc.name),
        "owner": sc.owner,
        "track": sc.track,
        "levels": sc.levels,
        "level": score["level"],
    });
    let Some(level) = score["level"].as_str() else {
        return out;
    };
    let o = outcomes(score);
    out["provisional"] = json!(next::provisional(sc, level, &o));
    out["next"] = next::next_step(sc, level, &o);
    let hidden = score["rules"]["redacted"] == true;
    if let Some(rules) = score["rules"].as_object().filter(|_| !hidden) {
        out["rules"] = rules
            .iter()
            .map(|(n, r)| rule_row(sc, judged, n, r))
            .collect();
    } else if !score["rules"].is_null() {
        out["rules"] = score["rules"].clone();
    }
    out
}

/// The whole view of one entity with nothing withheld, for an operator previewing a page from
/// their own checkout (`seikika display preview`). `None` when there is no such entity.
pub fn local_view(m: &Manifest, d: &Derived, id: &str) -> Option<Value> {
    let e = d.entities.get(id)?;
    let entity = json!({"id": id, "kind": e.kind, "fields": e.fields});
    let mut scores = Map::new();
    for sc in &m.scorecards {
        let Some(score) = d.scores.get(&sc.name).and_then(|rows| rows.get(id)) else {
            continue;
        };
        let mut card = json!({"level": score.level});
        if let Some(rules) = &score.rules {
            let detailed: Map<String, Value> = rules
                .iter()
                .map(|(name, outcome)| {
                    let fix = sc
                        .rules
                        .iter()
                        .find(|r| &r.name == name)
                        .and_then(|r| r.fix.clone())
                        .filter(|_| outcome != "pass");
                    (name.clone(), json!({"outcome": outcome, "fix": fix}))
                })
                .collect();
            card["rules"] = Value::Object(detailed);
        }
        scores.insert(sc.name.clone(), card);
    }
    let mut relations = local_relations(m, d, id, e);
    let display = m.kinds.iter().find(|k| k.name == e.kind);
    let through: Vec<Value> = display
        .and_then(|k| k.display.as_ref())
        .into_iter()
        .flat_map(|d| &d.through)
        .filter_map(|t| {
            let mut reached = BTreeSet::from([id.to_owned()]);
            for step in &t.path {
                let (side, name, far) = match step.strip_prefix('^') {
                    Some(name) => ("in", name, "from"),
                    None => ("out", step.as_str(), "to"),
                };
                let mut next = BTreeSet::new();
                for at in &reached {
                    let Some(entity) = d.entities.get(at) else {
                        continue;
                    };
                    let edges = local_relations(m, d, at, entity);
                    let edges = edges[side].as_array().into_iter().flatten();
                    next.extend(
                        edges
                            .filter(|edge| edge["relation"] == name)
                            .filter_map(|edge| edge[far].as_str().map(str::to_owned)),
                    );
                }
                reached = next;
            }
            reached.remove(id);
            (!reached.is_empty()).then(|| through(t, reached))
        })
        .collect();
    if !through.is_empty() {
        relations["through"] = through.into();
    }
    Some(entity_view(m, &entity, &scores, relations))
}

/// Entities reached over a kind's `display.through`, as the view carries them.
pub(crate) fn through(
    through: &seikika_model::manifest::DisplayThrough,
    reached: BTreeSet<String>,
) -> Value {
    json!({"path": through.path, "label": through.label, "direction": through.direction, "entities": reached})
}

/// Every edge of an entity in a checkout, with nothing withheld.
fn local_relations(m: &Manifest, d: &Derived, id: &str, e: &seikika_derive::Entity) -> Value {
    let inbound: Vec<Value> = e
        .inbound
        .iter()
        .flat_map(|(rel, from)| {
            from.iter()
                .map(move |f| json!({"relation": rel, "from": f}))
        })
        .collect();
    let mut outbound: Vec<Value> = d
        .entities
        .iter()
        .flat_map(|(to, t)| {
            t.inbound
                .iter()
                .filter(|(_, from)| from.iter().any(|f| f == id))
                .map(move |(rel, _)| json!({"relation": rel, "to": to}))
        })
        .collect();
    if let Some(kind) = m.kinds.iter().find(|k| k.name == e.kind) {
        for (name, f) in &kind.fields {
            if let Some(to) = crate::reads::field_ref(d, kind, e, name, f) {
                outbound.push(json!({"relation": name, "to": to}));
            }
        }
    }
    json!({"in": inbound, "out": outbound})
}

/// The whole view of one entity, built from what the caller may see: `entity` as
/// `shape_entity` returns it and `scores` as `shape_scores` does.
pub fn entity_view(
    m: &Manifest,
    entity: &Value,
    scores: &Map<String, Value>,
    relations: Value,
) -> Value {
    let empty = Map::new();
    let fields = entity["fields"].as_object().unwrap_or(&empty);
    let kind_name = entity["kind"].as_str().unwrap_or_default();
    let kind = m.kinds.iter().find(|k| k.name == kind_name);
    let judged = judged::judged_rules(m);
    let standings: Vec<Value> = m
        .scorecards
        .iter()
        .filter_map(|sc| Some(standing(sc, &judged, scores.get(&sc.name)?)))
        .collect();
    let mut view = json!({
        "apiVersion": API_VERSION,
        "id": entity["id"],
        "name": fields.get("title").or(fields.get("name")).unwrap_or(&entity["id"]),
        "kind": {
            "name": kind_name,
            "title": kind.and_then(|k| k.title.as_deref()).unwrap_or(kind_name),
            "description": kind.and_then(|k| k.description.as_deref()).map(str::trim),
        },
        "owner": owner(m, kind, fields),
        "location": location(m, fields),
        "facts": display_facts(m, kind, fields),
        "fields": fields,
        "standings": standings,
        "relations": relations,
        "page": page_for(kind),
    });
    if let Some(program) = expressions::Program::new(&view["page"]) {
        let mut entity = fields.clone();
        entity.insert("id".into(), view["id"].clone());
        let levels = scores
            .iter()
            .filter_map(|(card, s)| Some((card.clone(), s["level"].as_str()?.to_owned())))
            .collect();
        let next: Map<String, Value> = view["standings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| !s["next"].is_null() && s["next"]["state"] != "none")
            .filter_map(|s| Some((s["scorecard"].as_str()?.to_owned(), s["next"].clone())))
            .collect();
        let facts = expression_view(&view["owner"], &view["location"], next);
        let subject = subject(m, Value::Object(entity), facts, levels);
        view["blocks"] = Value::Object(program.evaluate(&subject));
    }
    view
}

/// The page spec a kind's entities use: its template with the kind's display keys applied.
fn page_for(kind: Option<&Kind>) -> Value {
    match kind {
        Some(k) => seikika_model::page::resolve(k).page,
        None => seikika_model::page::templates()
            .remove(seikika_model::page::DEFAULT_TEMPLATE)
            .unwrap_or(Value::Null),
    }
}

#[cfg(test)]
mod tests;
