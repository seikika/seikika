//! An entity's running workloads (docs/design/kubernetes-workloads.md): records a connector read
//! from its clusters, found by the labels a kind's `workloads` rule gives.
//!
//! Workloads are not entities. They are shown only through the entity they run, to whoever may
//! view it and the rule's facet, so nothing about a workload shows who may not see its entity.

mod live;
mod markdown;
mod selector;

use crate::access::{Caller, Visibility, facet_needs, redacted};
use crate::routes::{problem, snapshot_for, with_snapshot};
use crate::state::{AppState, Published};
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::get;
pub(crate) use live::is_live;
pub(crate) use markdown::{activity_markdown, log_markdown, markdown};
use seikika_connect::hub::rfc3339;
use seikika_expr::{Expr, ExprValue};
use seikika_model::manifest::{Connector, Kind, WorkloadRule, parse_duration};
use seikika_model::{Manifest, extend};
use seikika_store::{InputSnapshot, Record};
use selector::{Labels, Selector};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Workloads in one answer; `total` counts the rest.
const MAX_SHOWN: usize = 200;

/// One workload as its connector read it.
#[derive(Debug)]
struct Workload {
    record: Record,
    labels: Labels,
    /// The labels of the pods it makes, which teams often label instead of the workload.
    pod_labels: Labels,
}

impl Workload {
    fn new(record: Record) -> Self {
        let labels = |field: &str| {
            record.data[field]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        };
        Workload {
            labels: labels("labels"),
            pod_labels: labels("podLabels"),
            record,
        }
    }

    fn text(&self, field: &str) -> &str {
        self.record.data[field].as_str().unwrap_or_default()
    }

    /// Those that need attention first, then by where they run.
    fn order(&self) -> (u8, &str, &str, &str, &str) {
        let urgency = match self.text("status") {
            "failed" | "degraded" => 0,
            "progressing" => 1,
            _ => 2,
        };
        let place = |f| self.text(f);
        (
            urgency,
            place("cluster"),
            place("namespace"),
            place("name"),
            place("kind"),
        )
    }

    fn shown(&self) -> Value {
        let mut data = self.record.data.clone();
        if let Some(fields) = data.as_object_mut() {
            fields.remove("podLabels");
            fields.insert("id".into(), json!(self.record.external_id));
        }
        data
    }

    /// What can be read about it now: what its connector answers, if this portal runs it.
    fn reads(&self, s: &AppState) -> Vec<String> {
        let mut declared = s.manifest.connectors.iter();
        let connector = declared.find(|c| c.name == self.record.connector);
        connector.map_or_else(Vec::new, |c| crate::live::reads(s, c, &self.record.kind))
    }
}

/// The workloads of one snapshot that some kind's rule reads.
#[derive(Debug, Default)]
pub struct Workloads(Vec<Workload>);

impl Workloads {
    pub(crate) fn take(manifest: &Manifest, inputs: InputSnapshot) -> Self {
        let rules: Vec<&WorkloadRule> = manifest
            .kinds
            .iter()
            .filter_map(|k| k.workloads.as_ref())
            .collect();
        if rules.is_empty() {
            return Workloads::default();
        }
        let records = inputs.records.into_iter();
        Workloads(
            records
                .filter(|r| rules.iter().any(|w| w.reads(&r.connector, &r.kind)))
                .map(Workload::new)
                .collect(),
        )
    }

    fn of(&self, rule: &WorkloadRule, wanted: &Selection) -> Vec<&Workload> {
        let mut found: Vec<&Workload> = self
            .0
            .iter()
            .filter(|w| rule.reads(&w.record.connector, &w.record.kind) && wanted.picks(w))
            .collect();
        found.sort_by(|a, b| a.order().cmp(&b.order()));
        found
    }

    /// The name a connector entry's records give its cluster.
    fn cluster(&self, connector: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|w| w.record.connector == connector)
            .map(|w| w.text("cluster"))
    }
}

/// What a rule's `select` gives.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selected {
    selector: String,
    namespace: Option<String>,
    cluster: Option<String>,
}

struct Selection {
    text: String,
    selector: Selector,
    namespace: Option<String>,
    cluster: Option<String>,
}

impl Selection {
    /// `None` for an entity that says nothing about where it runs.
    fn of(
        rule: &WorkloadRule,
        manifest: &Manifest,
        entity: &Value,
    ) -> Result<Option<Self>, String> {
        let policy = ExprValue::from_json(&Value::Object(manifest.policies.clone()));
        let entity = ExprValue::from_json(entity);
        let given = Expr::compile(&rule.select)?
            .eval(&[("entity", &entity), ("policy", &policy)])?
            .to_json()?;
        if given.is_null() {
            return Ok(None);
        }
        let given: Selected = serde_json::from_value(given)
            .map_err(|e| format!("the kind's workloads rule gives no valid selection: {e}"))?;
        let set = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        Ok(Some(Selection {
            selector: Selector::parse(&given.selector)?,
            text: given.selector,
            namespace: set(given.namespace),
            cluster: set(given.cluster),
        }))
    }

    fn picks(&self, w: &Workload) -> bool {
        self.namespace
            .as_deref()
            .is_none_or(|n| n == w.text("namespace"))
            && self
                .cluster
                .as_deref()
                .is_none_or(|c| c == w.text("cluster"))
            && (self.selector.matches(&w.labels) || self.selector.matches(&w.pod_labels))
    }

    fn shown(&self) -> Value {
        json!({"selector": self.text, "namespace": self.namespace, "cluster": self.cluster})
    }
}

/// The facet that keeps `caller` from what a rule finds: the rule's own, or that of a field its
/// `select` reads, since what it finds would tell them the field's value. A `select` that uses
/// `entity` as a whole, as `entity['name']` does, may read any field, and one that uses an
/// extension's namespace may read any field of it.
pub(crate) fn withheld<'a>(
    kind: &'a Kind,
    select: &str,
    facet: Option<&'a str>,
    admin: bool,
    vis: Visibility,
) -> Option<&'a str> {
    let hidden = |facet: Option<&'a str>| facet.filter(|f| !vis.allows_facet(admin, Some(f)));
    let named = seikika_expr::analysis::analyse(select)
        .ok()
        .filter(|a| !a.value_identifiers.contains("entity"))
        .map(|a| a.fields);
    let reads = |name: &String| {
        let root = name
            .split_once(extend::SEPARATOR)
            .map_or(name.as_str(), |(namespace, _)| namespace);
        named
            .as_ref()
            .is_none_or(|fields| fields.iter().any(|f| f == name || f == root))
    };
    hidden(facet).or_else(|| {
        kind.fields
            .iter()
            .filter(|(name, _)| reads(name))
            .find_map(|(_, field)| hidden(field.facet.as_deref()))
    })
}

/// Whether the caller, who may see the workloads, may read their logs too: `Ok` if so, and
/// otherwise the facet that keeps them out, or `None` when the portal shows no logs at all.
fn may_read_logs(rule: &WorkloadRule, admin: bool, vis: Visibility) -> Result<(), Option<&str>> {
    match rule.logs_facet() {
        Some(facet) if vis.allows_facet(admin, Some(facet)) => Ok(()),
        facet => Err(facet),
    }
}

/// What the caller gets for one entity.
enum Found<'a> {
    /// The entity's kind has no rule, or the entity runs nowhere.
    None,
    Withheld(&'a str),
    /// The rule or the entity's selector cannot be read.
    Unreadable(String),
    Workloads(&'a WorkloadRule, Selection, Vec<&'a Workload>),
}

fn find<'a>(
    s: &'a AppState,
    p: &'a Published,
    caller: &Caller,
    id: &str,
    vis: Visibility,
) -> Found<'a> {
    let Some(entity) = p.derived.entities.get(id).filter(|_| vis.view) else {
        return Found::None;
    };
    let kind = s.manifest.kinds.iter().find(|k| k.name == entity.kind);
    let Some((kind, rule)) = kind.and_then(|k| Some((k, k.workloads.as_ref()?))) else {
        return Found::None;
    };
    if let Some(facet) = withheld(kind, &rule.select, rule.facet.as_deref(), caller.admin, vis) {
        return Found::Withheld(facet);
    }
    let mut fields = entity.fields.clone();
    fields.insert("id".into(), json!(id));
    match Selection::of(rule, &s.manifest, &Value::Object(fields)) {
        Ok(Some(wanted)) => {
            let found = p.workloads.of(rule, &wanted);
            Found::Workloads(rule, wanted, found)
        }
        Ok(None) => Found::None,
        Err(why) => Found::Unreadable(why),
    }
}

/// A record's connector, kind and external id.
pub(crate) type RecordId = (String, String, String);

/// The records behind the workloads `caller` may see on `id`, for a refresh of the entity.
pub(crate) fn records(
    s: &AppState,
    p: &Published,
    caller: &Caller,
    id: &str,
    vis: Visibility,
) -> Vec<RecordId> {
    match find(s, p, caller, id, vis) {
        Found::Workloads(_, _, found) => found
            .into_iter()
            .take(MAX_SHOWN)
            .map(|w| {
                let r = &w.record;
                (r.connector.clone(), r.kind.clone(), r.external_id.clone())
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// When a connector entry last read all records of a kind, and whether that is longer ago than its
/// freshness policy allows.
pub(crate) fn last_read(s: &AppState, c: &Connector, kind: &str) -> (Option<u64>, bool) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let last = s.hub.last_read(&c.name, kind);
    let policy = c.freshness.get(kind).and_then(|f| parse_duration(f));
    // A read is due once the policy has passed; one more period says it did not come.
    let late = policy.is_some_and(|d| {
        last.is_some_and(|at| now.saturating_sub(at) > d.as_secs().saturating_mul(2) + 60)
    });
    (last, late)
}

/// When each connector entry the rule reads last read its cluster in full.
fn clusters(s: &AppState, p: &Published, rule: &WorkloadRule, wanted: &Selection) -> Vec<Value> {
    let mut out = Vec::new();
    for c in &s.manifest.connectors {
        let Some(kind) = c.records.iter().find(|r| rule.reads(&c.name, r)) else {
            continue;
        };
        let name = p.workloads.cluster(&c.name).or_else(|| configured(c));
        if let (Some(name), Some(wanted)) = (name, &wanted.cluster)
            && name != wanted
        {
            continue;
        }
        let (last, late) = last_read(s, c, kind);
        out.push(json!({"connector": c.name, "cluster": name,
                        "last_read": last.map(rfc3339), "stale": late}));
    }
    out
}

/// The cluster's name in the manifest, when it is written there and not taken from elsewhere.
fn configured(c: &Connector) -> Option<&str> {
    c.config
        .as_ref()?
        .get("cluster")
        .and_then(Value::as_str)
        .filter(|n| !n.contains("${"))
}

#[derive(Deserialize)]
struct Snap {
    min_snapshot: Option<String>,
}

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/entities/{id}/workloads", get(workloads))
        .merge(live::routes())
}

/// `GET /v1/entities/{id}/workloads`: what the entity runs, and how fresh that is.
async fn workloads(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Snap>,
) -> Response {
    let caller = match s.caller(&headers).await {
        Ok(c) => c,
        Err(r) => return r,
    };
    let p = match snapshot_for(&s, q.min_snapshot.as_deref()).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let vis = match s.visibility(&caller, &[id.as_str()]).await {
        Ok(v) => v[0],
        Err(r) => return r,
    };
    if !vis.view || !p.derived.entities.contains_key(&id) {
        return problem(
            StatusCode::NOT_FOUND,
            "not-found",
            format!("no entity {id}"),
        );
    }
    let mut body = json!({"snapshot": p.snapshot_id, "entity": id, "selection": null,
                          "clusters": [], "items": [], "total": 0, "logs": null});
    match find(&s, &p, &caller, &id, vis) {
        Found::None => {}
        Found::Withheld(facet) => {
            let needs = facet_needs(Some(facet)).unwrap_or("can_view_details");
            body["items"] = redacted(&p.derived, &id, needs);
        }
        Found::Unreadable(why) => body["problem"] = json!(why),
        Found::Workloads(rule, wanted, found) => {
            body["selection"] = wanted.shown();
            body["total"] = json!(found.len());
            let shown = found.iter().take(MAX_SHOWN).map(|w| {
                let mut item = w.shown();
                item["reads"] = json!(w.reads(&s));
                item
            });
            body["items"] = shown.collect();
            body["logs"] = match may_read_logs(rule, caller.admin, vis) {
                Ok(()) => json!(true),
                Err(None) => Value::Null,
                Err(facet) => {
                    let needs = facet_needs(facet).unwrap_or("can_view_details");
                    redacted(&p.derived, &id, needs)
                }
            };
            let clusters = clusters(&s, &p, rule, &wanted);
            if let (Some(name), true) = (&wanted.cluster, clusters.is_empty()) {
                body["problem"] = json!(format!("this portal reads no cluster named {name:?}"));
            }
            body["clusters"] = json!(clusters);
        }
    }
    unkept(with_snapshot(&p, body))
}

/// What one caller may see must not be kept by a shared cache.
pub(crate) fn unkept(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response
}
