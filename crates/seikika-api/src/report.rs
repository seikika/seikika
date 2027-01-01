//! The shared read model for the live portal report and a generated snapshot.

use crate::access::{Caller, Guard, Reader, Visibility, protect_extension_fields, redacted};
use crate::routes::problem;
use crate::state::{AppState, Published};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use seikika_derive::{Derived, judged, model_kinds};
use seikika_model::Manifest;
use seikika_model::manifest::{Field, Kind};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::Digest;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) mod collection_reads;
mod collections;
mod etag;
mod publications;
mod source_tree;
mod standards;
use source_tree::child_report;
pub mod rebellion;
mod rebellion_metrics;
pub use publications::{ReportPublications, Viewer};

/// Whether this score belongs to a comparison peer instead of the subject.
pub fn is_peer(d: &Derived, card: &str, id: &str) -> bool {
    d.comparisons
        .get(card)
        .is_some_and(|c| c.peers.iter().any(|p| p == id))
}

fn own_scores(d: &Derived) -> Map<String, Value> {
    d.scores
        .iter()
        .map(|(card, rows)| {
            let rows: Map<String, Value> = rows
                .iter()
                .filter(|(id, _)| !is_peer(d, card, id))
                .map(|(id, s)| (id.clone(), json!(s)))
                .collect();
            (card.clone(), Value::Object(rows))
        })
        .collect()
}

/// Represent whole measures as integer JSON values where they can be transmitted exactly.
pub fn number(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

fn progress_towards_zero(from: f64, now: f64) -> Value {
    let percent = if from > 0.0 {
        ((from - now) / from * 1000.0).round() / 10.0
    } else if now > 0.0 {
        0.0
    } else {
        100.0
    };
    json!({"from": number(from), "now": number(now), "percentDone": percent})
}

/// Compare campaign progress against the baseline captured at its start.
pub fn paydown(start: &Value, p: &seikika_derive::CampaignProgress) -> Value {
    let mut out = json!({
        "start": start["start"],
        "recorded": start["recorded"],
        "entitiesShort": progress_towards_zero(
            start["short"].as_f64().unwrap_or(0.0),
            (p.in_scope - p.meeting) as f64
        ),
    });
    if let (Some(a), Some(b)) = (start["measure"].as_f64(), p.measure) {
        out["measure"] = progress_towards_zero(a, b);
    }
    out
}

/// Shape comparisons with their definitions, evidence, and participant scores.
pub fn comparison_defs(m: &seikika_model::Manifest, d: &Derived) -> Map<String, Value> {
    d.comparisons
        .iter()
        .map(|(name, c)| {
            let mut v = json!(c);
            let ids = || std::iter::once(&c.subject).chain(&c.peers);
            v["titles"] = ids()
                .map(|id| (id.clone(), json!(title_of(d, id))))
                .collect::<Map<String, Value>>()
                .into();
            v["facts"] = ids()
                .filter_map(|id| {
                    let entity = d.entities.get(id)?;
                    let fields: Map<_, _> = entity
                        .fields
                        .iter()
                        .filter(|(field, _)| !matches!(field.as_str(), "report" | "reportError"))
                        .map(|(field, value)| (field.clone(), value.clone()))
                        .collect();
                    Some((id.clone(), json!(fields)))
                })
                .collect::<Map<String, Value>>()
                .into();
            let sc = m.scorecards.iter().find(|s| &s.name == name);
            let kind = d
                .entities
                .get(&c.subject)
                .and_then(|entity| m.kinds.iter().find(|k| k.name == entity.kind));
            if let (Some(sc), Some(kind)) = (sc, kind) {
                let reads: Map<String, Value> = sc
                    .rules
                    .iter()
                    .map(|r| {
                        let mut fields: Vec<String> = std::iter::once(r.check.as_str())
                            .chain(r.value.as_deref())
                            .filter_map(|cel| seikika_expr::analysis::analyse(cel).ok())
                            .flat_map(|a| a.fields)
                            .filter(|f| kind.fields.contains_key(f))
                            .collect();
                        fields.sort();
                        fields.dedup();
                        (r.name.clone(), json!(fields))
                    })
                    .collect();
                v["reads"] = reads.into();
                v["fields"] = kind
                    .fields
                    .iter()
                    .map(|(f, fd)| (f.clone(), json!(fd.description.as_deref().map(str::trim))))
                    .collect::<Map<String, Value>>()
                    .into();
            }
            let scores = d.scores.get(name);
            v["scores"] = ids()
                .filter_map(|id| Some((id.clone(), json!(scores?.get(id)?))))
                .collect::<Map<String, Value>>()
                .into();
            (name.clone(), v)
        })
        .collect()
}

/// Resolve an entity's display title, or use its identity when it has no title.
pub fn title_of<'a>(d: &'a Derived, id: &'a str) -> &'a str {
    d.entities
        .get(id)
        .and_then(|e| e.fields.get("title"))
        .and_then(Value::as_str)
        .unwrap_or(id)
}

/// Add the selector and its concrete implementers for a trait-scoped standard.
/// Legacy responses keep their original kind field and shape.
pub fn with_scorecard_target(
    m: &Manifest,
    card: &seikika_model::manifest::Scorecard,
    mut definition: Value,
) -> Value {
    if let Some(name) = &card.target_trait {
        if let Some(object) = definition.as_object_mut() {
            object.remove("kind");
        }
        definition["trait"] = json!(name);
        definition["targetKinds"] = json!(
            m.kinds
                .iter()
                .filter(|k| card.targets_kind(k))
                .map(|k| &k.name)
                .collect::<BTreeSet<_>>()
        );
    }
    definition
}

fn scorecard_defs(m: &seikika_model::Manifest) -> Map<String, Value> {
    let judged = judged::judged_rules(m);
    let meta_kinds = model_kinds::meta_kinds(m);
    m.scorecards
        .iter()
        .map(|sc| {
            let rules: Map<String, Value> = sc
                .rules
                .iter()
                .map(|r| {
                    let basis = if judged.contains(&(sc.name.clone(), r.name.clone())) {
                        "judged"
                    } else {
                        "measured"
                    };
                    let mut def = json!({
                        "level": r.level,
                        "fix": r.fix,
                        "check": r.check,
                        "basis": basis
                    });
                    if let Some(t) = &r.title {
                        def["title"] = json!(t.trim());
                    }
                    if let Some(why) = &r.rationale {
                        def["rationale"] = json!(why.trim());
                    }
                    if !r.links.is_empty() {
                        def["links"] = json!(r.links);
                    }
                    if r.value.is_some() {
                        def["value"] = json!(r.value);
                        def["better"] = json!(r.better);
                        def["unit"] = json!(r.unit);
                    }
                    (r.name.clone(), def)
                })
                .collect();
            let mut def = json!({
                "title": sc.title,
                "description": sc.description.as_deref().map(str::trim),
                "rationale": sc.rationale.as_deref().map(str::trim),
                "links": sc.links,
                "kind": sc.kind,
                "levels": sc.levels,
                "owner": sc.owner,
                "track": sc.track,
                "rules": rules
            });
            if let Some(c) = &sc.compare {
                def["compare"] = json!(c);
            } else {
                // A meta-standard rates part of the portal's own model; a standard rates the work.
                let meta = model_kinds::is_meta_scorecard(m, sc, &meta_kinds);
                def["role"] = json!(if meta { "meta" } else { "standard" });
            }
            if let Some(a) = &sc.applies_to {
                def["appliesTo"] = json!(a.trim());
            }
            (sc.name.clone(), with_scorecard_target(m, sc, def))
        })
        .collect()
}

/// Combine campaign definitions, current progress, and any recorded starting point.
pub fn campaign_defs(
    m: &seikika_model::Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
) -> Map<String, Value> {
    m.campaigns
        .iter()
        .map(|c| {
            let progress = d.campaigns.get(&c.name);
            let since = starts
                .get(&c.name)
                .zip(progress)
                .map(|(s, p)| paydown(s, p));
            let includes: Vec<Value> = c
                .includes
                .iter()
                .map(|i| {
                    json!({
                        "scorecard": i.scorecard,
                        "atLeast": i.at_least,
                        "rules": i.rules
                    })
                })
                .collect();
            (
                c.name.clone(),
                json!({
                    "title": c.title,
                    "track": c.track,
                    "owner": c.owner,
                    "description": c.description,
                    "start": c.start,
                    "end": c.end,
                    "targetPercent": c.target_percent(),
                    "draft": c.draft,
                    "includes": includes,
                    "status": progress.map(|p| &p.status),
                    "inScope": progress.map(|p| p.in_scope),
                    "meeting": progress.map(|p| p.meeting),
                    "percent": progress.map(|p| p.percent),
                    "onTarget": progress.map(|p| p.on_target),
                    "measure": progress.and_then(|p| p.measure).map(number),
                    "sinceStart": since,
                    "milestones": progress.map(|p| &p.milestones),
                    "entities": progress.map(|p| &p.entities),
                }),
            )
        })
        .collect()
}

/// Identify scored entities that are still missing a judgment-based assessment.
pub fn unassessed(m: &seikika_model::Manifest, d: &Derived) -> Map<String, Value> {
    let kinds = judged::assessment_kinds(m);
    let cards: BTreeSet<String> = judged::judged_rules(m)
        .into_iter()
        .map(|(sc, _)| sc)
        .collect();
    let assessed = |id: &str| {
        d.entities.get(id).is_some_and(|e| {
            e.inbound.values().flatten().any(|src| {
                d.entities
                    .get(src)
                    .is_some_and(|s| kinds.contains(s.kind.as_str()))
            })
        })
    };
    cards
        .iter()
        .filter_map(|card| {
            let ids: Vec<&String> = d
                .scores
                .get(card)?
                .keys()
                .filter(|id| !is_peer(d, card, id) && !assessed(id))
                .collect();
            (!ids.is_empty()).then(|| (card.clone(), json!(ids)))
        })
        .collect()
}

fn rubric_defs(m: &Manifest, namespace: &str) -> Map<String, Value> {
    m.rubrics
        .iter()
        .map(|rubric| {
            let mut definition = json!(rubric);
            definition["rubricHash"] = json!(seikika_model::rubrics::rubric_hash(rubric));
            (format!("rubric:{}/{}", namespace, rubric.name), definition)
        })
        .collect()
}

/// Build the shared report document for the viewer's audience or an offline publication.
pub fn snapshot(
    m: &Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    audience: Option<&Audience<'_>>,
) -> Value {
    snapshot_with_publications(m, d, starts, audience, &ReportPublications::default())
}

/// Build a report with the current portal's staged publications.
pub fn snapshot_with_publications(
    m: &Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    audience: Option<&Audience<'_>>,
    publications: &ReportPublications,
) -> Value {
    let children = published_children(m, d, audience, publications);
    compose_snapshot(
        m,
        d,
        starts,
        audience,
        publications,
        children,
        Compose::default(),
    )
}

/// Compose an offline report from the current evaluation and its reviewed local components.
/// Descendant actions are stripped at the publication boundary.
pub fn component_snapshot(
    m: &Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    publications: &ReportPublications,
    components: Vec<Value>,
) -> Result<Value, String> {
    let mut children = published_children(m, d, None, publications);
    for mut component in components {
        let key = component["key"].as_str().ok_or("missing component key")?;
        if children.iter().any(|child| child["key"] == key) {
            return Err(format!(
                "portal {}: local component {key:?} conflicts with a published child of the same key",
                m.portal.name
            ));
        }
        remove_child_actions(&mut component["report"]);
        children.push(component);
    }
    Ok(compose_snapshot(
        m,
        d,
        starts,
        None,
        publications,
        children,
        Compose::default(),
    ))
}

fn published_children(
    m: &Manifest,
    d: &Derived,
    audience: Option<&Audience<'_>>,
    publications: &ReportPublications,
) -> Vec<Value> {
    let mut children = projected_children(m, d, audience, publications.frozen)
        .iter()
        .map(StaticChild::to_value)
        .collect();
    publications.append(&mut children, &viewer_of(audience), publications::now());
    children
}

/// Who reads, as the federation sources' audiences see it.
fn viewer_of<'a>(audience: Option<&'a Audience<'_>>) -> Viewer<'a> {
    audience.map_or_else(Viewer::default, |a| Viewer {
        guest: a.guest,
        admin: a.reader.admin,
        signed_in: a.subject.is_some(),
        groups: Some(&a.groups),
    })
}

/// The report's own decisions section and the rollup of every decision below it.
type Decided = (Option<Value>, Option<Value>);

/// How a live read composes its report beyond what an offline one does.
#[derive(Default)]
struct Compose {
    /// Decisions already worked out for this read (for its ETag), rather than read again.
    decided: Option<Decided>,
    /// Each child as its entry and publication block, without its report.
    summary: bool,
}

fn compose_snapshot(
    m: &Manifest,
    d: &Derived,
    starts: &Map<String, Value>,
    audience: Option<&Audience<'_>>,
    publications: &ReportPublications,
    mut children: Vec<Value>,
    compose: Compose,
) -> Value {
    let filtered = audience.map(|a| restrict(m, d, a));
    let collection = d;
    let d = filtered.as_ref().unwrap_or(d);
    let namespace = m
        .policies
        .get("reportNamespace")
        .and_then(Value::as_str)
        .unwrap_or(&m.portal.name);
    let catalog = report_catalog(d);
    let catalog_aliases = visible_aliases(m, &catalog, &children);
    let mut report = json!({
        "portal": m.portal.title.as_deref().unwrap_or(&m.portal.name),
        "portalName": namespace,
        "organization": organization(m),
        "snapshot": d.snapshot,
        "catalog": catalog,
        "actions": if audience.is_some_and(|a| a.guest) { Vec::new() } else { actions(m, collection, d, audience) },
        "catalogAliases": catalog_aliases,
        "kinds": kind_defs(m),
        "kindGroups": kind_group_defs(m),
        "tracks": track_defs(m),
        "campaigns": campaign_defs(m, d, starts),
        "scorecards": scorecard_defs(m),
        "pageTemplates": seikika_model::page::templates(),
        "assessmentKinds": judged::assessment_kinds(m),
        "rubrics": rubric_defs(m, namespace),
        "unassessed": unassessed(m, d),
        "comparisons": comparison_defs(m, d),
        "repoRollup": m.policies.get("repoRollup").cloned().unwrap_or(Value::Null),
    });
    // What grows with the catalog is moved in, because `json!` copies what it is given.
    report["entityOverview"] = Value::Object(public_entity_overviews(m, d));
    report["entities"] = Value::Object(entity_details(m, d, collection, audience));
    report["scores"] = Value::Object(own_scores(d));
    report["views"] = Value::Object(crate::view::report_views(m, d));
    if let Some(branding) = m
        .portal
        .branding
        .as_ref()
        .and_then(|branding| branding.report())
    {
        report["branding"] = json!(branding);
    }
    if !m.collections.is_empty() {
        report["collections"] = json!(collections::project(m, d, audience, None));
    }
    standards::publish(m, &children, &mut report);
    let (local, summary) = compose.decided.unwrap_or_else(|| {
        let as_of = rebellion::now();
        let local = local_decisions(m, d, audience, publications, as_of);
        let summary = rebellion_metrics::rollup(local.as_ref(), &children, as_of);
        (local, summary)
    });
    if let Some(local) = local {
        report["rebellion"] = local;
    }
    if let Some(summary) = summary {
        report["rebellionSummary"] = summary;
    }
    if compose.summary {
        children.iter_mut().for_each(summarize);
    }
    report["children"] = Value::Array(children);
    source_tree::compact(&mut report);
    report
}

/// The manifest's tracks, by name, as the report shows them.
fn track_defs(m: &Manifest) -> Map<String, Value> {
    m.tracks
        .iter()
        .map(|t| {
            (
                t.name.clone(),
                json!({
                    "title": t.title,
                    "owner": t.owner,
                    "description": t.description.as_deref().map(str::trim),
                    "links": t.links
                }),
            )
        })
        .collect()
}

/// The manifest's kind groups, in order, as the report shows them.
fn kind_group_defs(m: &Manifest) -> Vec<Value> {
    m.kind_groups
        .iter()
        .map(|g| {
            json!({
                "name": g.name,
                "title": g.title,
                "description": g.description.as_deref().map(str::trim),
                "kinds": g.kinds
            })
        })
        .collect()
}

/// A child entry with its report reduced to who published it and how fresh it is; the full
/// report is one read away (`/v1/views/report/children/{key}`).
fn summarize(child: &mut Value) {
    if let Some(Value::Object(mut report)) = child.as_object_mut().and_then(|c| c.remove("report"))
    {
        let keep = ["portal", "portalName", "snapshot", "publication"];
        report.retain(|field, _| keep.contains(&field.as_str()));
        child["summary"] = Value::Object(report);
    }
}

/// This portal's own decisions as this audience may see them, as of `as_of`.
fn local_decisions(
    m: &Manifest,
    d: &Derived,
    audience: Option<&Audience<'_>>,
    publications: &ReportPublications,
    as_of: u64,
) -> Option<Value> {
    publications
        .root
        .as_ref()
        .and_then(|root| match rebellion::LocalDecisions::load(root, as_of) {
            Ok(decisions) => decisions.publication_for(d, m, |assignment, binding| {
                audience.is_none_or(|a| {
                    let scope = &assignment.binding.scope;
                    let kind = d.entities.get(scope).map(|entity| entity.kind.as_str());
                    crate::rebellion::binding_visible(
                        m,
                        assignment,
                        kind,
                        a.subject,
                        &a.reader,
                        a.visibility(scope),
                    ) && crate::rebellion::case_binding_visible(
                        a.subject,
                        a.reader.admin,
                        assignment,
                        binding,
                    )
                })
            }),
            Err(e) => {
                tracing::warn!(error = %e, "local standard decisions unavailable");
                Some(json!({"error":"Standard decisions unavailable"}))
            }
        })
}

fn field_def(m: &Manifest, kind: &Kind, name: &str, f: &Field) -> Value {
    let mut field = json!({"type": f.ty});
    if let Some(unit) = &f.unit {
        field["unit"] = json!(unit);
    }
    if let Some(items) = &f.items {
        field["items"] = json!(items);
    }
    if let Some(values) = &f.values {
        field["values"] = json!(values);
    }
    if let Some(description) = f
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        field["description"] = json!(description);
    }
    if Guard::field(Some(f)).restricted() {
        return field;
    }
    if let Some(owner) = f.owner.as_ref().or(kind.owner.as_ref()) {
        field["owner"] = json!(owner);
    }
    if let Some(origin) = m.field_origins.get(&(kind.name.clone(), name.to_owned())) {
        field["definitionSource"] = json!(origin);
    }
    let inputs = calculation_inputs(kind, name, f.computed.as_deref());
    if !inputs.is_empty() {
        field["computedInputs"] = json!(inputs);
    }
    field
}

/// The expression itself can read deployment policy or restricted fields.
fn calculation_inputs(kind: &Kind, name: &str, expression: Option<&str>) -> BTreeSet<String> {
    let Some(reads) = expression.and_then(|expr| seikika_expr::analysis::analyse(expr).ok()) else {
        return BTreeSet::new();
    };
    reads
        .fields
        .into_iter()
        .chain(
            reads
                .entity_paths
                .into_iter()
                .map(|(ns, field)| format!("{ns}.{field}")),
        )
        .filter(|input| {
            input != name
                && kind
                    .fields
                    .get(input)
                    .is_some_and(|f| !Guard::field(Some(f)).restricted())
        })
        .collect()
}

/// Titles, display hints, field types, and outgoing relation definitions for the report.
fn kind_defs(m: &Manifest) -> Map<String, Value> {
    let model = model_kinds::model_kinds(m);
    m.kinds.iter().map(|kind| {
        let fields: Map<String, Value> = kind.fields.iter()
            .map(|(name, f)| (name.clone(), field_def(m, kind, name, f)))
            .collect();
        let mut def = json!({"title": kind.title, "description": kind.description.as_deref().map(str::trim), "fields": fields});
        if !kind.relations.is_empty() {
            let relations: Map<String, Value> = kind.relations.iter().map(|(name, relation)| {
                let mut definition = json!({"to": relation.to, "many": relation.is_many()});
                if let Some(bounds) = &relation.cardinality {
                    definition["cardinality"] = json!(bounds);
                }
                (name.clone(), definition)
            }).collect();
            def["relations"] = json!(relations);
        }
        // A kind whose display names no facts features the fields its scorecards read (tier 0).
        let inferred = seikika_model::page::inferred_facts(m, kind);
        if !inferred.is_empty() { def["inferredFacts"] = json!(inferred); }
        if let Some(display) = &kind.display {
            def["display"] = json!(display);
        }
        // Each extension's own words for its namespace, so readers label `ocr.code` as the owner
        // chose rather than as a field named "Ocr code".
        let namespaces: Map<String, Value> = m.kind_extensions.iter()
            .filter(|ext| ext.kind == kind.name)
            .filter_map(|ext| ext.display.as_ref().map(|display| (ext.namespace.clone(), json!(display))))
            .collect();
        if !namespaces.is_empty() { def["namespaces"] = json!(namespaces); }
        // Readers use the guide as it ships unless the kind's display keys change it; a reserved
        // kind's page is the `model` template with its own section's question.
        if kind.reserved || kind.display.as_ref().is_some_and(|d| d.shapes_page()) {
            def["page"] = seikika_model::page::resolve(kind).page;
        }
        // The core declares it in every portal, so readers can list it with nothing in it yet.
        if kind.reserved {
            def["reserved"] = json!(true);
            def["docs"] = json!(seikika_model::reserved::docs(&kind.name));
        }
        // The part of the portal's own model the kind holds, or null for the work's kinds: readers put
        // the model with the meta-standards, and a missing key marks a report from before this.
        def["model"] = json!(model.get(kind.name.as_str()).map(|part| part.as_str()));
        // A kind that holds records about the standards without being part of the model, such as a
        // package's waivers, says so; readers put it with the meta-standards too. A reserved kind
        // that describes the work, such as Language, says so too, or readers would list it as meta
        // (D01M9EKW8TNHM234TH7H35BRR3J).
        match kind.role {
            Some(seikika_model::KindRole::Meta) => def["role"] = json!("meta"),
            Some(seikika_model::KindRole::Standard) if kind.reserved => def["role"] = json!("standard"),
            _ => {}
        }
        (kind.name.clone(), def)
    }).collect()
}

fn report_catalog(d: &Derived) -> BTreeMap<String, Vec<String>> {
    let mut catalog: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, e) in &d.entities {
        catalog.entry(e.kind.clone()).or_default().push(id.clone());
    }
    catalog
}

fn visible_aliases<'a>(
    m: &'a Manifest,
    catalog: &BTreeMap<String, Vec<String>>,
    children: &[Value],
) -> Vec<&'a seikika_model::manifest::CatalogAlias> {
    m.federation
        .iter()
        .flat_map(|f| &f.catalog_aliases)
        .filter(|alias| {
            catalog
                .get(&alias.kind)
                .is_some_and(|ids| ids.binary_search(&alias.to).is_ok())
                && child_report(children, &alias.source).is_some_and(|report| {
                    report["catalog"][&alias.kind]
                        .as_array()
                        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(&alias.from)))
                })
        })
        .collect()
}

/// A `ref` field is an edge too, named by the field (`Group.parent`), as the API's graph reads it,
/// unless a declared relation of the same name already carries it.
fn ref_edges<'a>(
    d: &'a Derived,
    kinds: &BTreeMap<&String, &seikika_model::manifest::Kind>,
    outgoing: &mut BTreeMap<&'a str, Vec<Value>>,
    incoming: &mut BTreeMap<&'a str, Vec<Value>>,
    audience: Option<&Audience<'_>>,
) {
    for (id, entity) in &d.entities {
        let Some(kind) = kinds.get(&entity.kind) else {
            continue;
        };
        for (name, field) in &kind.fields {
            let guard = Guard::field(Some(field));
            if guard.restricted() && !audience.is_some_and(|a| !a.guest && a.reads(id, guard)) {
                continue;
            }
            let Some(to) = crate::reads::field_ref(d, kind, entity, name, field) else {
                continue;
            };
            outgoing
                .entry(id)
                .or_default()
                .push(json!({"relation": name, "to": to}));
            incoming
                .entry(to)
                .or_default()
                .push(json!({"relation": name, "from": id}));
        }
    }
}

/// Collect public fields needed on catalog rows and entity page headers.
pub fn public_entity_overviews(m: &seikika_model::Manifest, d: &Derived) -> Map<String, Value> {
    const FIELDS: &[&str] = &[
        "title",
        "displayName",
        "name",
        "description",
        "owner",
        "ownership",
        "links",
        "repositoryUrl",
        "sourceUrl",
        "visibility",
        "defaultBranch",
        "repository",
        "commit",
        "portalPresent",
        "scanError",
        "docsUrl",
        "runbookUrl",
        "grafanaUrl",
        "dashboardUrl",
        "onCallUrl",
        "registryUrl",
    ];
    let kinds: BTreeMap<_, _> = m
        .kinds
        .iter()
        .map(|kind| (&kind.name, &kind.fields))
        .collect();
    d.entities
        .iter()
        .filter_map(|(id, entity)| {
            let defs = kinds.get(&entity.kind)?;
            let mut overview = Map::new();
            for name in FIELDS {
                let Some(field) = defs.get(*name) else {
                    continue;
                };
                if !matches!(field.facet.as_deref(), None | Some("public")) {
                    continue;
                }
                let Some(value) = entity.fields.get(*name) else {
                    continue;
                };
                let presentation = if *name == "ownership" {
                    json!({ "owner": value["owner"].as_str(), "status": value["status"].as_str() })
                } else {
                    value.clone()
                };
                overview.insert((*name).to_owned(), presentation);
            }
            (!overview.is_empty()).then(|| (id.clone(), Value::Object(overview)))
        })
        .collect()
}

/// Per-entity access for a live report request.
pub struct Audience<'a> {
    subject: Option<&'a str>,
    reader: Reader,
    guest: bool,
    entities: BTreeMap<&'a str, Visibility>,
    /// Groups named by report-source audiences that the viewer is a member of.
    groups: BTreeSet<String>,
}

impl Audience<'_> {
    fn visibility(&self, id: &str) -> Visibility {
        self.entities.get(id).copied().unwrap_or_default()
    }

    fn reads(&self, id: &str, guard: Guard<'_>) -> bool {
        self.visibility(id).allows(&self.reader, guard)
    }
}

/// Remove hidden entities and project score and campaign data before it reaches the browser.
fn restrict(m: &Manifest, d: &Derived, audience: &Audience<'_>) -> Derived {
    let mut d = d.clone();
    d.entities.retain(|id, entity| {
        if !audience.visibility(id).view {
            return false;
        }
        if let Some(kind) = m.kinds.iter().find(|kind| kind.name == entity.kind) {
            entity
                .fields
                .retain(|name, _| audience.reads(id, Guard::field(kind.fields.get(name))));
            protect_extension_fields(
                &mut entity.fields,
                &kind.fields,
                |guard| audience.reads(id, guard),
                |_| None,
            );
            entity
                .provenance
                .retain(|name, _| seikika_model::extend::get(&entity.fields, name).is_some());
        }
        true
    });
    for card in &m.scorecards {
        if let Some(scores) = d.scores.get_mut(&card.name) {
            scores.retain(|id, score| {
                if !audience.reads(id, Guard::score(card, "summary")) {
                    return false;
                }
                if !audience.reads(id, Guard::score(card, "details")) {
                    score.rules = None;
                    score.evidence.clear();
                    score.measures.clear();
                    score.values.clear();
                }
                true
            });
        }
    }
    d.comparisons.retain(|name, comparison| {
        let view = m
            .scorecards
            .iter()
            .find(|card| &card.name == name)
            .is_some_and(|card| {
                std::iter::once(&comparison.subject)
                    .chain(&comparison.peers)
                    .all(|id| {
                        audience.reads(id, Guard::score(card, "summary"))
                            && audience.reads(id, Guard::score(card, "details"))
                    })
            });
        if !view && let Some(scores) = d.scores.get_mut(name) {
            for peer in &comparison.peers {
                scores.remove(peer);
            }
        }
        view
    });
    for campaign in &m.campaigns {
        if let Some(progress) = d.campaigns.get_mut(&campaign.name) {
            restrict_campaign(m, campaign, progress, audience);
        }
    }
    d
}

fn restrict_campaign(
    m: &Manifest,
    campaign: &seikika_model::manifest::Campaign,
    progress: &mut seikika_derive::CampaignProgress,
    audience: &Audience<'_>,
) {
    progress.entities.retain(|id, _| {
        crate::reads::reads_campaign(m, campaign, audience.visibility(id), &audience.reader)
    });
    if progress.entities.len() != progress.in_scope {
        progress.in_scope = progress.entities.len();
        progress.meeting = progress
            .entities
            .values()
            .filter(|entity| entity.meeting)
            .count();
        progress.percent = (100 * progress.meeting)
            .checked_div(progress.in_scope)
            .unwrap_or(0) as u8;
        progress.on_target = progress.in_scope > 0 && progress.percent >= progress.target_percent;
        progress.measure = None;
        for milestone in &mut progress.milestones {
            milestone.met = progress.in_scope > 0 && progress.percent >= milestone.target_percent;
        }
    } else if progress.entities.keys().any(|id| {
        campaign.includes.iter().any(|include| {
            m.scorecards
                .iter()
                .find(|card| card.name == include.scorecard)
                .is_some_and(|card| !audience.reads(id, Guard::score(card, "details")))
        })
    }) {
        progress.measure = None;
    }
}

fn entity_details(
    m: &Manifest,
    d: &Derived,
    collection: &Derived,
    audience: Option<&Audience<'_>>,
) -> Map<String, Value> {
    let mut outgoing: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    let mut incoming: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for (id, entity) in &d.entities {
        for (relation, sources) in &entity.inbound {
            for from in sources.iter().filter(|id| d.entities.contains_key(*id)) {
                outgoing
                    .entry(from)
                    .or_default()
                    .push(json!({"relation": relation, "to": id}));
                incoming
                    .entry(id)
                    .or_default()
                    .push(json!({"relation": relation, "from": from}));
            }
        }
    }
    let kinds: BTreeMap<_, _> = m.kinds.iter().map(|kind| (&kind.name, kind)).collect();
    ref_edges(d, &kinds, &mut outgoing, &mut incoming, audience);
    d.entities
        .iter()
        .map(|(id, entity)| {
            let children_kind = m.federation.as_ref().and_then(|f| f.portals.as_ref());
            let fields = entity_fields(
                collection,
                id,
                kinds.get(&entity.kind).map(|kind| &kind.fields),
                children_kind == Some(&entity.kind),
                audience,
            );
            // A namespaced field's provenance (`ci.minutes`) travels with its namespace (`ci`).
            let provenance: Map<String, Value> = entity
                .provenance
                .iter()
                .filter(|(k, _)| fields.contains_key(k.split('.').next().unwrap_or(k.as_str())))
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect();
            let object = |parts: [(&str, Value); 2]| {
                Value::Object(parts.map(|(k, v)| (k.to_owned(), v)).into_iter().collect())
            };
            let mut detail = object([
                ("fields", Value::Object(fields)),
                ("provenance", Value::Object(provenance)),
            ]);
            // ReportEntity.relations is optional. Preserve both directions whenever either
            // has edges, but keep isolated entities small for the 16 MiB publication limit.
            let inbound = incoming.remove(id.as_str()).unwrap_or_default();
            let outbound = outgoing.remove(id.as_str()).unwrap_or_default();
            if !inbound.is_empty() || !outbound.is_empty() {
                detail["relations"] = object([("in", inbound.into()), ("out", outbound.into())]);
            }
            (id.clone(), detail)
        })
        .collect()
}

/// Fields that can participate in the reader's report projection.
fn reportable_field(name: &str, is_child_portal: bool) -> bool {
    !matches!(name, "report" | "reportError")
        && !(is_child_portal
            && matches!(
                name,
                "actions" | "runner" | "dir" | "git" | "path" | "error"
            ))
}

// Only entity details get redaction markers. Aggregates use the restricted fields.
fn entity_fields(
    collection: &Derived,
    id: &str,
    definitions: Option<&BTreeMap<String, seikika_model::manifest::Field>>,
    is_child_portal: bool,
    audience: Option<&Audience<'_>>,
) -> Map<String, Value> {
    let mut fields = collection.entities[id]
        .fields
        .iter()
        .filter_map(|(field, value)| {
            if !reportable_field(field, is_child_portal) {
                return None;
            }
            let guard = Guard::field(definitions.and_then(|fields| fields.get(field)));
            if !guard.restricted() {
                return Some((field.clone(), value.clone()));
            }
            audience.filter(|a| !a.guest).map(|a| {
                let visible = if a.reads(id, guard) {
                    value.clone()
                } else {
                    redacted(collection, id, guard)
                };
                (field.clone(), visible)
            })
        })
        .collect();
    if let Some(defs) = definitions {
        protect_extension_fields(
            &mut fields,
            defs,
            |guard| audience.is_some_and(|a| !a.guest && a.reads(id, guard)),
            |guard| {
                audience
                    .filter(|a| !a.guest)
                    .map(|_| redacted(collection, id, guard))
            },
        );
    }
    fields
}

fn organization(m: &Manifest) -> Option<&str> {
    m.connectors.iter().find_map(|connector| {
        connector
            .config
            .as_ref()?
            .get("githubOrg")?
            .get("organization")?
            .as_str()
    })
}

fn children(m: &Manifest, d: &Derived, audience: Option<&Audience<'_>>) -> Vec<Value> {
    static_children(m, d, audience)
        .iter()
        .map(StaticChild::to_value)
        .collect()
}

/// A child this portal publishes from one of its own entities (a `Portal`, or a repository in a
/// GitHub organization), borrowed from the snapshot: a read that ends in 304 never copies the
/// report, which a repository in the organization controls (threat model F1).
pub(super) struct StaticChild<'a> {
    /// The entity it is published from: two children can share a key, never an entity.
    pub(super) id: &'a str,
    pub(super) key: &'a str,
    title: &'a str,
    pub(super) commit: Option<&'a str>,
    pub(super) report: Option<&'a Value>,
    pub(super) error: Option<&'static str>,
    guest: bool,
}

impl StaticChild<'_> {
    fn to_value(&self) -> Value {
        let mut child = json!({
            "key": self.key,
            "title": self.title,
            "commit": self.commit,
            "report": self.report,
            "error": self.error,
        });
        if self.guest {
            remove_child_actions(&mut child["report"]);
        }
        child
    }
}

/// The children this portal publishes from its own entities that this audience may see, borrowed
/// from the snapshot.
pub(super) fn static_children<'a>(
    m: &Manifest,
    d: &'a Derived,
    audience: Option<&Audience<'_>>,
) -> Vec<StaticChild<'a>> {
    projected_children(m, d, audience, false)
}

// Private checkpoints contain raw fields from other workers. A restricted
// field is never implicit publication authority. Carry the reserved Portal
// publication only from an actual federation or workspace record.
fn frozen_child_report<'a>(
    m: &Manifest,
    e: &'a seikika_derive::Entity,
    field: &str,
) -> Option<&'a Value> {
    if e.kind == "Repository" {
        return public_child_field(m, e, field);
    }
    if e.kind != "Portal" || !matches!(field, "report" | "reportError") {
        return None;
    }
    let source = e.provenance.get(field)?.strip_prefix("connector:")?;
    let connector = m.connectors.iter().find(|c| c.name == source)?;
    if (connector.package == "builtin:federation"
        || connector.package == "builtin:workspace"
        || (connector.package == "builtin:runner"
            && connector
                .config
                .as_ref()
                .is_some_and(|cfg| cfg["inspect"] == true)))
        && e.records
            .iter()
            .any(|(name, kind, _)| name == source && kind == "portal")
    {
        e.fields.get(field)
    } else {
        None
    }
}

// A private checkpoint's child index is public too. Withhold restricted
// fields from its metadata as well as from the entity detail.
fn child_field<'a>(
    m: &Manifest,
    e: &'a seikika_derive::Entity,
    field: &str,
    frozen: bool,
) -> Option<&'a Value> {
    let value = e.fields.get(field)?;
    if frozen {
        let field = m
            .kinds
            .iter()
            .find(|k| k.name == e.kind)
            .and_then(|k| k.fields.get(field));
        if Guard::field(field).restricted() {
            return None;
        }
    }
    Some(value)
}

fn projected_children<'a>(
    m: &Manifest,
    d: &'a Derived,
    audience: Option<&Audience<'_>>,
    frozen: bool,
) -> Vec<StaticChild<'a>> {
    let kind = m.federation.as_ref().and_then(|f| f.portals.as_deref());
    let github = organization(m).is_some();
    let guest = audience.is_some_and(|a| a.guest);
    let own = format!("portal:{}", m.portal.name);
    d.entities
        .iter()
        .filter(|(id, _)| {
            audience.is_none_or(|a| {
                let v = a.visibility(id);
                v.view && (v.details || a.reader.admin || guest)
            })
        })
        .filter_map(|(id, e)| {
            let visible = |field| child_field(m, e, field, frozen);
            let published = |field| {
                (if guest {
                    public_child_field(m, e, field)
                } else if frozen && e.fields.contains_key(field) {
                    visible(field).or_else(|| frozen_child_report(m, e, field))
                } else {
                    visible(field)
                })
                .filter(|value| !value.is_null())
            };
            let report = published("report").filter(|value| value.is_object());
            let error = published("reportError").and_then(Value::as_str);
            let github_report =
                github && e.kind == "Repository" && (report.is_some() || error.is_some());
            let child_portal = !guest && kind == Some(&e.kind) && *id != own;
            if !github_report && !child_portal {
                return None;
            }
            let key = visible("key")
                .or_else(|| visible("name"))
                .and_then(Value::as_str)
                .unwrap_or(id);
            Some(StaticChild {
                id,
                key,
                title: visible("title").and_then(Value::as_str).unwrap_or(key),
                commit: visible("git")
                    .and_then(|git| git["commit"].as_str())
                    .or_else(|| visible("commit").and_then(Value::as_str)),
                report,
                error: error
                    .or_else(|| visible("error").and_then(Value::as_str))
                    .map(|_| "The child snapshot could not be read.")
                    .or_else(|| {
                        report
                            .is_none()
                            .then_some("No child snapshot has been published.")
                    }),
                guest,
            })
        })
        .collect()
}

fn public_child_field<'a>(
    manifest: &Manifest,
    entity: &'a seikika_derive::Entity,
    field: &str,
) -> Option<&'a Value> {
    let source = entity.provenance.get(field)?.strip_prefix("connector:")?;
    let connector = manifest.connectors.iter().find(|c| c.name == source)?;
    let github = connector.config.as_ref()?.get("githubOrg")?;
    // The raw operator field stays private. Only a committed public publication enters this view.
    if crate::connectors::is_github_org(connector)
        && github["reports"] == true
        && github["publicOnly"] == true
        && entity.records.iter().any(|(name, _, _)| name == source)
    {
        entity.fields.get(field)
    } else {
        None
    }
}

/// Strip action offers throughout an offline publication, including its own root.
/// Only the authenticated federated-actions path may dispatch child actions.
pub fn remove_child_actions(report: &mut Value) {
    let mut pending = vec![report];
    while let Some(value) = pending.pop() {
        let Some(report) = value.as_object_mut() else {
            continue;
        };
        report.remove("actions");
        for (name, rows) in report {
            if matches!(name.as_str(), "children" | "sourceTree")
                && let Some(children) = rows.as_array_mut()
            {
                pending.extend(
                    children
                        .iter_mut()
                        .filter_map(|child| child.get_mut("report")),
                );
            }
        }
    }
}

fn actions(
    m: &Manifest,
    collection: &Derived,
    d: &Derived,
    audience: Option<&Audience<'_>>,
) -> Vec<Value> {
    seikika_exec::federation::offered(m, collection)
        .iter()
        .filter(|offered| {
            offered.entity.as_ref().is_none_or(|id| {
                audience.is_none_or(|a| {
                    let v = a.visibility(id);
                    v.view && (v.details || a.reader.admin)
                })
            })
        })
        .map(|offered| {
            let mut action = seikika_exec::federation::describe(offered, d);
            action["scope"] = json!(offered.action.scope);
            action["permission"] = json!(offered.action.permission);
            if let Some(child) = &offered.child {
                action["portal"] = json!({"name": child.portal, "key": child.key});
            } else if let Some(options) = d.options.get(&offered.action.name) {
                let choices: Map<_, _> = options
                    .iter()
                    .map(|(input, targets)| {
                        let targets: Map<_, _> = targets
                            .iter()
                            .filter(|(id, _)| d.entities.contains_key(*id))
                            .map(|(id, values)| (id.clone(), json!(values)))
                            .collect();
                        (input.clone(), Value::Object(targets))
                    })
                    .collect();
                action["choices"] = json!(choices);
            }
            action
        })
        .collect()
}

fn federation_problem(
    state: &AppState,
    input_version: u64,
    public_sources: Option<&BTreeSet<&str>>,
) -> Option<FederationProblem> {
    if crate::connectors::disabled() {
        return None;
    }
    let pending = |connector, record| {
        state
            .hub
            .first_sync(connector, record)
            .is_none_or(|version| input_version < version)
    };
    let failed = |connector, record| {
        state.hub.first_sync(connector, record).is_some()
            && state.hub.last_read(connector, record).is_none()
    };
    let mut waiting = public_sources.is_none()
        && crate::connectors::reads_children(state)
        && pending(seikika_model::federation::CONNECTOR, "portal");
    for connector in &state.manifest.connectors {
        let organization = crate::connectors::is_github_org(connector);
        let published = public_sources
            .map_or(organization && connector.runtime == "in-image", |sources| {
                sources.contains(connector.name.as_str())
            });
        if !published {
            continue;
        }
        if organization && failed(&connector.name, "federated-repo") {
            return Some((
                StatusCode::BAD_GATEWAY,
                "organization-read-failed",
                "Unable to read the GitHub organization. Check the connector status and GitHub credential.",
            ));
        }
        // A connector can leave out a kind that its settings turn off. No read of it will come.
        let offered = |record: &&String| {
            state.hub.registration(&connector.name).is_none()
                || state.hub.can_resync(&connector.name, record)
                || state.hub.first_sync(&connector.name, record).is_some()
        };
        if public_sources.is_some()
            && connector
                .records
                .iter()
                .filter(offered)
                .any(|record| failed(&connector.name, record))
        {
            return Some((
                StatusCode::BAD_GATEWAY,
                "public-source-read-failed",
                "Unable to read one of the public report sources",
            ));
        }
        waiting |= connector
            .records
            .iter()
            .filter(offered)
            .any(|kind| pending(&connector.name, kind));
    }
    if public_sources.is_some() {
        return waiting.then_some((
            StatusCode::SERVICE_UNAVAILABLE,
            "reading-public-sources",
            "Waiting for the first read of the public report sources",
        ));
    }
    waiting.then_some((
        StatusCode::SERVICE_UNAVAILABLE,
        "reading-children",
        "Waiting for the first read of the federation sources",
    ))
}

#[derive(Default, Deserialize)]
pub(crate) struct ReportQuery {
    #[serde(default)]
    partial: bool,
    /// `full` (the default) nests each child's report; `summary` gives each child's entry and
    /// publication block, with the report one read away at `children/{key}`.
    #[serde(default)]
    children: Option<String>,
}

/// The signed-in report, with read permissions applied before publishing any JSON.
pub(crate) async fn view(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ReportQuery>,
    headers: HeaderMap,
) -> Response {
    crate::graphql::rest(
        state,
        headers,
        None,
        crate::graphql::documents::REPORT,
        json!({"partial":query.partial, "children":query.children}),
    )
    .await
}

pub(crate) async fn report_data(
    read: &crate::graphql::Read,
    partial: bool,
    children: Option<String>,
) -> Result<(String, Value), Response> {
    let crate::graphql::Read {
        state,
        caller,
        snapshot: published,
        ..
    } = read;
    let summary = match children.as_deref() {
        None | Some("full") => false,
        Some("summary") => true,
        Some(_) => {
            return Err(problem(
                StatusCode::BAD_REQUEST,
                "bad-request",
                "children is full or summary",
            ));
        }
    };
    let federation = federation_problem(state, published.input_version, None);
    if !partial && let Some((status, code, detail)) = federation {
        return Err(problem(status, code, detail));
    }
    let audience = signed_in_audience(state, caller, published).await?;
    compose_live(
        state,
        published,
        &audience,
        Some(caller),
        federation,
        LiveRead {
            if_none_match: read.if_none_match.as_ref(),
            summary,
            now: publications::now(),
        },
    )
}

/// One child of the signed-in report, with its full report: what a summary read leaves out.
pub(crate) async fn view_child(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(key): axum::extract::Path<String>,
    headers: HeaderMap,
) -> Response {
    crate::graphql::rest(
        state,
        headers,
        None,
        crate::graphql::documents::CHILD,
        json!({"key":key}),
    )
    .await
}

pub(crate) async fn child_data(
    read: &crate::graphql::Read,
    key: String,
) -> Result<(String, Value), Response> {
    let crate::graphql::Read {
        state,
        caller,
        snapshot: published,
        ..
    } = read;
    let audience = signed_in_audience(state, caller, published).await?;
    let viewer = viewer_of(Some(&audience));
    let entry = state
        .report_publications
        .visible_entry(&key, &viewer, publications::now())
        .or_else(|| {
            children(&state.manifest, &published.derived, Some(&audience))
                .into_iter()
                .find(|child| child["key"] == key.as_str())
        });
    let Some(entry) = entry else {
        return Err(problem(StatusCode::NOT_FOUND, "not-found", "no such child"));
    };
    let body = entry.to_string();
    let etag = format!(
        "\"{}\"",
        sha2::Sha256::digest(body.as_bytes())
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let cache = [
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        (header::ETAG, etag.clone()),
    ];
    if read
        .if_none_match
        .as_ref()
        .is_some_and(|v| v.as_bytes() == etag.as_bytes())
    {
        return Err((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    Ok((etag, entry))
}

/// What a signed-in caller may see of this snapshot, and which source audiences they are in.
async fn signed_in_audience<'a>(
    state: &AppState,
    caller: &'a Caller,
    published: &'a Published,
) -> Result<Audience<'a>, Response> {
    let ids: Vec<_> = published
        .derived
        .entities
        .keys()
        .map(String::as_str)
        .collect();
    let access = state.visibility(caller, &ids).await?;
    let groups = state
        .member_groups(&caller.user, &state.report_publications.audience_groups())
        .await?;
    Ok(Audience {
        subject: Some(&caller.subject),
        reader: caller.reader.clone(),
        guest: false,
        groups,
        entities: ids.into_iter().zip(access).collect(),
    })
}

pub(crate) fn guest_view(
    state: &AppState,
    if_none_match: Option<&header::HeaderValue>,
) -> Option<Response> {
    let sources = public_sources(&state.manifest);
    if sources.is_empty() {
        return None;
    }
    let Some(published) = state.snapshot() else {
        return Some(problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "starting",
            "no snapshot yet",
        ));
    };
    let audience = Audience {
        subject: None,
        reader: Reader::default(),
        guest: true,
        groups: BTreeSet::new(),
        entities: published
            .derived
            .entities
            .iter()
            .filter(|(_, entity)| published_for_guests(entity, &sources))
            .map(|(id, _)| {
                (
                    id.as_str(),
                    Visibility {
                        view: true,
                        details: false,
                    },
                )
            })
            .collect(),
    };
    let federation = federation_problem(state, published.input_version, Some(&sources));
    Some(live_report(
        state,
        &published,
        &audience,
        None,
        federation,
        LiveRead {
            if_none_match,
            summary: false,
            now: publications::now(),
        },
    ))
}

pub(crate) fn public_sources(manifest: &Manifest) -> BTreeSet<&str> {
    manifest
        .policies
        .get("publicReportSources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

pub(crate) fn published_for_guests(
    entity: &seikika_derive::Entity,
    sources: &BTreeSet<&str>,
) -> bool {
    !entity.records.is_empty()
        && entity
            .records
            .iter()
            .all(|(name, _, _)| sources.contains(name.as_str()))
        && (!matches!(entity.kind.as_str(), "Repository" | "Workflow")
            || entity.fields.get("visibility").and_then(Value::as_str) == Some("public"))
}

pub(crate) fn guest_service_entity(
    manifest: &Manifest,
    derived: &Derived,
    id: &str,
    sources: &BTreeSet<&str>,
) -> Option<Value> {
    let entity = derived.entities.get(id)?;
    if !matches!(entity.kind.as_str(), "Service" | "ServiceEnvironment")
        || !published_for_guests(entity, sources)
    {
        return None;
    }
    let audience = Audience {
        subject: None,
        reader: Reader::default(),
        guest: true,
        groups: BTreeSet::new(),
        entities: BTreeMap::new(),
    };
    let kind = manifest
        .kinds
        .iter()
        .find(|kind| kind.name == entity.kind)?;
    let fields = entity_fields(derived, id, Some(&kind.fields), false, Some(&audience));
    Some(json!({"id": id, "kind": entity.kind, "fields": fields}))
}

type FederationProblem = (StatusCode, &'static str, &'static str);

struct LiveRead<'a> {
    if_none_match: Option<&'a header::HeaderValue>,
    summary: bool,
    now: u64,
}

fn live_report(
    state: &AppState,
    published: &Published,
    audience: &Audience<'_>,
    caller: Option<&Caller>,
    federation: Option<FederationProblem>,
    read: LiveRead<'_>,
) -> Response {
    match compose_live(state, published, audience, caller, federation, read) {
        Ok((etag, report)) => {
            crate::routes::unkept(([(header::ETAG, etag)], axum::Json(report)).into_response())
        }
        Err(response) => response,
    }
}

#[expect(
    clippy::result_large_err,
    reason = "preserve the HTTP status, body and headers for REST callers"
)]
fn compose_live(
    state: &AppState,
    published: &Published,
    audience: &Audience<'_>,
    caller: Option<&Caller>,
    federation: Option<FederationProblem>,
    read: LiveRead<'_>,
) -> Result<(String, Value), Response> {
    // The ETag comes first, from what the body is made of: a parent re-reading an unchanged
    // report receives 304 and no body, and the server builds nothing it would throw away.
    let LiveRead {
        if_none_match,
        summary,
        now,
    } = read;
    let prepared = etag::prepare(
        state,
        published,
        audience,
        caller,
        federation.as_ref(),
        summary,
        now,
    );
    let cache = [
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        (header::ETAG, prepared.etag.clone()),
    ];
    if if_none_match.is_some_and(|v| v.as_bytes() == prepared.etag.as_bytes()) {
        return Err((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    let mut children = children(&state.manifest, &published.derived, Some(audience));
    state
        .report_publications
        .append(&mut children, &viewer_of(Some(audience)), now);
    let mut report = compose_snapshot(
        &state.manifest,
        &published.derived,
        &Map::new(),
        Some(audience),
        &state.report_publications,
        children,
        Compose {
            decided: Some(prepared.decided),
            summary,
        },
    );
    report["snapshot"] = json!(published.snapshot_id);
    report["publication"] = publication_block(
        &state.manifest.portal.name,
        Some(published),
        published.as_of.as_deref(),
        &report,
    );
    if let Some(caller) = caller {
        // A guest's portal has the built-in views alone, and the modules are not served to them.
        let bundles = crate::bundles::of(state);
        if let Some(ui) = crate::bundles::describe(&state.manifest, &bundles) {
            report["ui"] = ui;
        }
        report["viewer"] = json!(caller.user);
    } else {
        report["viewerMethod"] = json!("guest");
        guest_definitions(&mut report);
    }
    if let Some((status, code, detail)) = federation {
        report["federationStatus"] = json!({
            "code": code, "detail": detail, "pending": status == StatusCode::SERVICE_UNAVAILABLE
        });
    }
    Ok((prepared.etag, report))
}

/// Read each report source when it is due (`refresh`, default 60 s), for as long as the server
/// runs. Remote git sources are cloned under `<state dir>/served/<portal>/sources`, and what each
/// source accepted is kept under `<state dir>/served/<portal>/publications`.
pub async fn sources_loop(state: Arc<AppState>) {
    let dir = crate::actions::served_dir(&state.manifest.portal.name);
    state.report_publications.remember(&dir).await;
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        state.report_publications.refresh(false, &dir).await;
    }
}

/// What a parent needs to judge this publication: which snapshot of which store it comes from,
/// and how old its oldest data is, counting every source it includes (a watermark: the oldest
/// observation anywhere below this portal, as this viewer sees it).
pub fn publication_block(
    portal: &str,
    published: Option<&Published>,
    own_as_of: Option<&str>,
    report: &Value,
) -> Value {
    let children = report["children"].as_array().into_iter().flatten();
    let below = children.filter_map(|child| {
        child["source"]["asOf"]
            .as_str()
            .or_else(|| child["report"]["publication"]["asOf"].as_str())
    });
    let summaries = report["children"].as_array().into_iter().flatten();
    let summarized = summaries.filter_map(|child| child["summary"]["publication"]["asOf"].as_str());
    let as_of = own_as_of.into_iter().chain(below).chain(summarized).min();
    let mut block = json!({"portal": portal});
    if let Some(p) = published {
        block["snapshot"] = json!(p.snapshot_id);
        block["inputVersion"] = json!(p.input_version);
        block["epoch"] = json!(p.epoch);
        block["store"] = json!(p.store);
    }
    if let Some(as_of) = as_of {
        block["asOf"] = json!(as_of);
    }
    block
}

fn guest_definitions(report: &mut Value) {
    let Some(catalog) = report["catalog"].as_object() else {
        return;
    };
    let kinds: BTreeSet<String> = catalog.keys().cloned().collect();
    let visible_kind = |definition: &Value| {
        definition["kind"]
            .as_str()
            .is_some_and(|kind| kinds.contains(kind))
    };
    let visible_kinds = |list: &mut Vec<Value>| {
        list.retain(|v| v.as_str().is_some_and(|kind| kinds.contains(kind)));
        !list.is_empty()
    };
    if let Some(cards) = report["scorecards"].as_object_mut() {
        cards.retain(|_, card| {
            if let Some(targets) = card.get_mut("targetKinds").and_then(Value::as_array_mut) {
                visible_kinds(targets)
            } else {
                visible_kind(card)
            }
        });
    }
    if let Some(rubrics) = report["rubrics"].as_object_mut() {
        rubrics.retain(|_, rubric| visible_kind(rubric));
    }
    if let Some(collections) = report.get_mut("collections").and_then(Value::as_array_mut) {
        collections.retain_mut(|collection| {
            collection
                .get_mut("kinds")
                .and_then(Value::as_array_mut)
                .is_some_and(visible_kinds)
        });
    }
    if let Some(definitions) = report["kinds"].as_object_mut() {
        definitions.retain(|kind, _| kinds.contains(kind));
    }
    let Some(cards) = report["scorecards"].as_object() else {
        return;
    };
    let cards: BTreeSet<String> = cards.keys().cloned().collect();
    for key in ["scores", "unassessed", "comparisons"] {
        if let Some(results) = report[key].as_object_mut() {
            results.retain(|name, _| cards.contains(name));
        }
    }
    if let Some(campaigns) = report["campaigns"].as_object_mut() {
        campaigns.retain(|_, campaign| {
            campaign["includes"].as_array().is_some_and(|includes| {
                includes.iter().all(|include| {
                    include["scorecard"]
                        .as_str()
                        .is_some_and(|name| cards.contains(name))
                })
            })
        });
    }
}

#[cfg(test)]
#[test]
fn guest_definitions_keep_only_visible_trait_implementers_and_collection_kinds() {
    let mut report = json!({
        "catalog": {"Service": ["service:prod"]},
        "scorecards": {
            "source": {"trait":"SourceLocated","targetKinds":["Library","Service"]},
            "internal": {"trait":"Internal","targetKinds":["Library"]},
            "legacy": {"kind":"Service"}
        },
        "scores": {
            "source":{"service:prod":{"level":"bronze"}},
            "internal":{},
            "legacy":{}
        },
        "collections": [
            {"name":"software","kinds":["Library","Service"],"members":["service:prod"]},
            {"name":"published","kinds":["Library"],"members":[]},
            {"name":"empty","kinds":["Service"],"members":[]}
        ]
    });
    guest_definitions(&mut report);
    assert_eq!(
        report["scorecards"]["source"]["targetKinds"],
        json!(["Service"])
    );
    assert!(report["scorecards"].get("internal").is_none());
    assert!(report["scores"].get("internal").is_none());
    assert_eq!(
        report["scores"]["source"]["service:prod"]["level"],
        "bronze"
    );
    assert_eq!(report["scorecards"]["legacy"]["kind"], "Service");
    assert_eq!(
        report["collections"],
        json!([
            {"name":"software","kinds":["Service"],"members":["service:prod"]},
            {"name":"empty","kinds":["Service"],"members":[]}
        ])
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use seikika_derive::{Entity, Score};

    #[test]
    fn report_includes_rubrics_before_any_assessments_are_published() {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "review", "title": "Design reviews", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [],
            "rubrics": [{"name": "design-quality", "kind": "Service",
                "criteria": [{"name": "documented", "question": "Can readers find the design?",
                    "guidance": "Pass when the design cites its sources."}],
                "links": [{"title": "Design guide", "url": "https://example.org/design"}]}],
        }))
        .unwrap();
        let report = snapshot(&manifest, &Derived::default(), &Map::new(), None);
        assert_eq!(report["portal"], "Design reviews");
        assert_eq!(report["portalName"], "review");
        assert_eq!(report["catalog"], json!({}));
        assert_eq!(report["assessmentKinds"], json!([]));
        assert_eq!(
            report["rubrics"]["rubric:review/design-quality"]["rubricHash"],
            seikika_model::rubrics::rubric_hash(&manifest.rubrics[0])
        );
        assert_eq!(
            report["rubrics"]["rubric:review/design-quality"]["criteria"][0]["question"],
            "Can readers find the design?"
        );
        assert_eq!(
            report["rubrics"]["rubric:review/design-quality"]["links"][0]["url"],
            "https://example.org/design"
        );
    }

    #[test]
    fn report_field_metadata_keeps_only_public_declared_calculation_inputs() {
        let mut manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [{"name": "Metric", "owner": "group:operators", "identityFrom": [], "sources": {"default": []},
                "fields": {"count": {"type": "integer", "facet": "public"}, "restricted": {"type": "integer", "facet": "owner"},
                    "total": {"type": "integer", "facet": "public", "computed": "entity.count + entity.restricted + policy.internalOffset"}}}]
        })).unwrap();
        manifest.field_origins.insert(
            ("Metric".into(), "total".into()),
            seikika_model::manifest::FieldOrigin {
                file: "fragments/metrics.yaml".into(),
                package: Some("metrics".into()),
                version: Some("1.0.0".into()),
            },
        );
        let definitions = kind_defs(&manifest);
        assert_eq!(
            definitions["Metric"]["fields"]["total"],
            json!({
                "type": "integer", "owner": "group:operators", "computedInputs": ["count"],
                "definitionSource": {"file": "fragments/metrics.yaml", "package": "metrics", "version": "1.0.0"}
            })
        );
    }

    #[test]
    fn report_kind_metadata_carries_each_extensions_display() {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [{"name": "Metric", "identityFrom": [], "fields": {}, "sources": {"default": []}}],
            "kindExtensions": [
                {"kind": "Metric", "namespace": "ci", "fields": {"coverage": {"type": "number"}},
                    "display": {"label": "Tested in CI", "facts": [{"field": "coverage", "label": "Line coverage", "unit": "%"}]}},
                {"kind": "Metric", "namespace": "bare", "fields": {"n": {"type": "integer"}}}
            ]
        })).unwrap();
        assert_eq!(
            kind_defs(&manifest)["Metric"]["namespaces"],
            json!({"ci": {"label": "Tested in CI", "facts": [{"field": "coverage", "label": "Line coverage", "unit": "%"}]}})
        );
    }

    #[test]
    fn report_kind_metadata_carries_outgoing_relation_cardinality() {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [{"name": "Metric", "identityFrom": [], "fields": {}, "sources": {"default": []},
                "relations": {
                    "parent": {"to": "Metric"}, "compares": {"to": "Metric", "many": true},
                    "covers": {"to": "Metric", "cardinality": {"outgoing": "1..*", "incoming": "0..1"}}
                }}]
        })).unwrap();
        assert_eq!(
            kind_defs(&manifest)["Metric"]["relations"],
            json!({
                "parent": {"to": "Metric", "many": false},
                "compares": {"to": "Metric", "many": true},
                "covers": {"to": "Metric", "many": true, "cardinality": {"outgoing": "1..*", "incoming": "0..1"}}
            })
        );
    }

    #[test]
    fn report_marks_model_kinds_and_scorecard_roles() {
        // The core declares the model kinds (D01M91JBXQ58ZQ5ECCKPE4DJB9W); a portal's own kinds
        // are work, whatever feeds them.
        let kind = |name: &str, reserved: bool| {
            json!({"name": name, "reserved": reserved, "identityFrom": ["c"],
            "sources": {"default": ["c"]}, "fields": {}, "map": [{"from": "meta/scorecard", "id": "x", "set": "{}"}]})
        };
        let card = |name: &str, kind: &str| {
            json!({"name": name, "kind": kind, "owner": "group:a",
            "levels": ["bronze"], "rules": [{"name": "r", "level": "bronze", "check": "true"}]})
        };
        // A package's kind that holds records about the standards (D01M99MSSYG6AVHB0KMES4WRTK9).
        let mut waiver = kind("Waiver", false);
        waiver["role"] = json!("meta");
        // A reserved kind that describes the work (D01M9EKW8TNHM234TH7H35BRR3J), and a portal's
        // own kind that claims the role without being reserved.
        let mut language = kind("Language", true);
        language["role"] = json!("standard");
        let mut team = kind("Team", false);
        team["role"] = json!("standard");
        let mut compare = card("vs", "Campaign");
        compare["compare"] = json!({"subject": "x", "peers": ["y"]});
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "p", "owner": "group:a", "seikika": "0.2"},
            "kinds": [kind("Scorecard", true), kind("Campaign", true), kind("Service", false), waiver, language, team],
            "scorecards": [card("program-quality", "Campaign"), card("service", "Service"), card("waivers", "Waiver"), compare],
        }))
        .unwrap();
        let report = snapshot(&manifest, &Derived::default(), &Map::new(), None);
        assert_eq!(report["kinds"]["Scorecard"]["model"], "scorecard");
        assert_eq!(report["kinds"]["Campaign"]["model"], "campaign");
        // Work kinds carry the key as null, so readers know the report marked them.
        assert!(
            report["kinds"]["Service"]
                .as_object()
                .unwrap()
                .contains_key("model")
        );
        assert_eq!(report["kinds"]["Service"]["model"], Value::Null);
        assert_eq!(report["kinds"]["Scorecard"]["reserved"], true);
        assert!(report["kinds"]["Service"].get("reserved").is_none());
        assert_eq!(
            report["kinds"]["Scorecard"]["docs"]["id"],
            "scorecard:<portal>/<name>"
        );
        assert!(report["kinds"]["Service"].get("docs").is_none());
        assert_eq!(report["scorecards"]["program-quality"]["role"], "meta");
        assert_eq!(report["scorecards"]["service"]["role"], "standard");
        assert_eq!(report["kinds"]["Waiver"]["role"], "meta");
        assert!(report["kinds"]["Service"].get("role").is_none());
        assert_eq!(report["kinds"]["Language"]["role"], "standard");
        assert!(report["kinds"]["Team"].get("role").is_none());
        assert_eq!(report["scorecards"]["waivers"]["role"], "meta");
        // A comparison is neither role.
        assert!(
            !report["scorecards"]["vs"]
                .as_object()
                .unwrap()
                .contains_key("role")
        );
    }

    #[test]
    fn report_does_not_publish_hidden_children_or_score_evidence() {
        let manifest: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "parent", "owner": "group:operators", "seikika": "0.2"},
            "federation": {"portals": "Portal"},
            "kinds": [{"name": "Portal", "identityFrom": [], "sources": {"default": []}, "fields": {
                "contact": {"type": "string", "facet": "owner"}
            }}],
            "scorecards": [{"name": "hygiene", "kind": "Portal", "owner": "group:operators",
                "levels": ["bronze"], "rules": []}],
        }))
        .unwrap();
        let mut derived = Derived::default();
        for name in ["public", "private"] {
            let id = format!("portal:{name}");
            derived.entities.insert(
                id.clone(),
                Entity {
                    kind: "Portal".into(),
                    fields: Map::from_iter([
                        ("report".into(), json!({"sensitive": name})),
                        ("contact".into(), json!("owner contact")),
                    ]),
                    provenance: BTreeMap::from([("contact".into(), "private source".into())]),
                    inbound: BTreeMap::new(),
                    records: Vec::new(),
                },
            );
            derived.scores.entry("hygiene".into()).or_default().insert(
                id,
                Score {
                    scope_unknown: false,
                    failed: Default::default(),
                    level: "none".into(),
                    rules: Some(BTreeMap::from([("rule".into(), "fail".into())])),
                    evidence: BTreeMap::from([("rule".into(), json!("owner evidence"))]),
                    measures: BTreeMap::new(),
                    values: BTreeMap::new(),
                },
            );
        }
        let audience = Audience {
            subject: None,
            reader: Reader::default(),
            guest: false,
            groups: BTreeSet::new(),
            entities: BTreeMap::from([(
                "portal:public",
                Visibility {
                    view: true,
                    details: false,
                },
            )]),
        };
        let report = snapshot(&manifest, &derived, &Map::new(), Some(&audience));
        assert_eq!(report["catalog"]["Portal"], json!(["portal:public"]));
        assert_eq!(report["children"], json!([]));
        assert_eq!(
            report["scores"]["hygiene"],
            json!({"portal:public": {"level": "none"}})
        );
        let entity = &report["entities"]["portal:public"];
        assert_eq!(
            entity["fields"],
            json!({"contact": {"redacted": true, "requires": "can_view_details", "visible_to": "its owners and portal admins"}})
        );
        assert_eq!(entity["provenance"], json!({}));
        let offline = snapshot(&manifest, &derived, &Map::new(), None);
        assert_eq!(offline["entities"]["portal:public"]["fields"], json!({}));
    }

    #[tokio::test]
    async fn partial_portal_report_keeps_local_data_while_waiting_for_federation() {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "parent", "owner": "group:operators", "seikika": "0.2"},
            "federation": {"children": [{"git": "../child", "key": "child"}]},
            "kinds": []
        });
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let store = Arc::new(seikika_store::SharedMem(Default::default()));
        let state = crate::app_state(manifest, &document, store, None, Default::default());
        let derived = Derived {
            entities: BTreeMap::from([(
                "service:local".into(),
                Entity {
                    kind: "Service".into(),
                    fields: Map::new(),
                    provenance: BTreeMap::new(),
                    inbound: BTreeMap::new(),
                    records: Vec::new(),
                },
            )]),
            ..Default::default()
        };
        state.current.send_replace(Some(Arc::new(crate::Published {
            misfiled: Default::default(),
            snapshot_id: "1.fixture".into(),
            permission_generation: 0,
            derived: Arc::new(derived),
            input_version: 1,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: String::new(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
            parts: Default::default(),
        })));
        let mut headers = HeaderMap::new();
        headers.insert("x-seikika-user", "reader".parse().unwrap());

        let complete = view(
            State(state.clone()),
            Query(ReportQuery::default()),
            headers.clone(),
        )
        .await;
        assert_eq!(complete.status(), StatusCode::SERVICE_UNAVAILABLE);
        let partial = view(
            State(state),
            Query(ReportQuery {
                partial: true,
                children: None,
            }),
            headers,
        )
        .await;
        assert_eq!(partial.status(), StatusCode::OK);
        assert_eq!(
            partial.headers()[header::CACHE_CONTROL],
            "private, no-store"
        );
        let body = axum::body::to_bytes(partial.into_body(), 16_384)
            .await
            .unwrap();
        let report: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(report["catalog"]["Service"], json!(["service:local"]));
        assert_eq!(report["federationStatus"]["pending"], true);
    }

    #[tokio::test]
    async fn a_kind_the_public_source_does_not_offer_is_not_waited_for() {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "connectors": [{"name": "feed", "package": "builtin:http", "runtime": "in-image",
                "config": {}, "records": ["workers", "worker-schedules"]}],
            "kinds": []
        });
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let store = Arc::new(seikika_store::SharedMem(Default::default()));
        let state = crate::app_state(manifest, &document, store, None, Default::default());
        let sources = BTreeSet::from(["feed"]);
        let code = || federation_problem(&state, 9, Some(&sources)).map(|problem| problem.1);
        let register = |kinds: &[&str]| {
            json!({"type": "register", "connector": "feed", "version": "1", "instance": "i",
                "capabilities": {"resync": kinds, "max_concurrency": 1}})
        };
        let read = |kind: &str, status: &str| {
            let mut request = seikika_connect::Request::new("feed", "resync", "background", 60_000);
            request.kinds = vec![kind.into()];
            let id = state.hub.enqueue(request);
            state
                .hub
                .update(|hub| hub.dispatch("feed", 1_800_000_000_000));
            let done = json!({"type": "complete", "command_id": id, "status": status});
            state.hub.on_messages("feed", &[done], 1);
        };
        assert_eq!(code(), Some("reading-public-sources"));
        state.hub.on_messages("feed", &[register(&["workers"])], 1);
        assert_eq!(code(), Some("reading-public-sources"));
        read("workers", "succeeded");
        assert_eq!(code(), None);

        let both = register(&["workers", "worker-schedules"]);
        state.hub.on_messages("feed", &[both], 1);
        assert_eq!(code(), Some("reading-public-sources"));
        read("worker-schedules", "failed");
        assert_eq!(code(), Some("public-source-read-failed"));
        state.hub.on_messages("feed", &[register(&["workers"])], 1);
        assert_eq!(code(), Some("public-source-read-failed"));
    }

    #[tokio::test]
    async fn guest_report_uses_live_public_scores_and_excludes_private_data() {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2", "branding": {"color": "#1ED760"}},
            "policies": {"publicReportSources": ["public-feed", "meta-catalog"]},
            "kinds": [
                {"name": "Repository", "identityFrom": [], "sources": {"default": []},
                    "fields": {"internal": {"type": "string", "facet": "owner"}}},
                {"name": "Scorecard", "identityFrom": [], "sources": {"default": []}, "fields": {}}
            ],
            "scorecards": [
                {"name": "meta-scorecard", "kind": "Scorecard", "owner": "group:operators",
                    "levels": ["bronze"], "rules": [], "facets": {"details": "public"}},
                {"name": "private-evidence", "kind": "Scorecard", "owner": "group:operators",
                    "levels": ["bronze"], "rules": [], "facets": {"details": "owner"}}
            ],
        });
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let store = Arc::new(seikika_store::SharedMem(Default::default()));
        let state = crate::app_state(manifest, &document, store, None, Default::default());
        let repo = |connector: &str, visibility: &str| Entity {
            kind: "Repository".into(),
            fields: Map::from_iter([
                ("visibility".into(), json!(visibility)),
                ("internal".into(), json!("private-field")),
            ]),
            provenance: BTreeMap::from([("internal".into(), "private-source".into())]),
            inbound: BTreeMap::new(),
            records: vec![(connector.into(), "repository".into(), "1".into())],
        };
        let mut card = repo("meta-catalog", "public");
        card.kind = "Scorecard".into();
        card.fields.clear();
        card.provenance.clear();
        let card_id = "scorecard:demo/repo-hygiene".to_owned();
        let score = Score {
            scope_unknown: false,
            failed: Default::default(),
            level: "bronze".into(),
            rules: Some(BTreeMap::from([("defined".into(), "pass".into())])),
            evidence: BTreeMap::from([("defined".into(), json!(["Fixture evidence"]))]),
            measures: BTreeMap::new(),
            values: BTreeMap::new(),
        };
        let derived = Derived {
            entities: BTreeMap::from([
                ("repository:public".into(), repo("public-feed", "public")),
                ("repository:private".into(), repo("public-feed", "private")),
                (
                    "repository:internal".into(),
                    repo("internal-feed", "public"),
                ),
                (card_id.clone(), card),
            ]),
            scores: ["meta-scorecard", "private-evidence"]
                .into_iter()
                .map(|name| {
                    (
                        name.into(),
                        BTreeMap::from([(card_id.clone(), score.clone())]),
                    )
                })
                .collect(),
            ..Default::default()
        };
        state.current.send_replace(Some(Arc::new(Published {
            misfiled: Default::default(),
            snapshot_id: "2.fixture".into(),
            permission_generation: 0,
            derived: Arc::new(derived),
            input_version: 2,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: String::new(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
            parts: Default::default(),
        })));
        let response = guest_view(&state, None).unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let unchanged = guest_view(&state, response.headers().get(header::ETAG)).unwrap();
        assert_eq!(unchanged.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(
            unchanged.headers()[header::ETAG],
            response.headers()[header::ETAG]
        );
        let unchanged_body = axum::body::to_bytes(unchanged.into_body(), 0)
            .await
            .unwrap();
        assert!(unchanged_body.is_empty());
        let body = axum::body::to_bytes(response.into_body(), 16_384)
            .await
            .unwrap();
        let report: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(report["viewerMethod"], "guest");
        assert_eq!(report["branding"], json!({"color": "#1ED760"}));
        assert_eq!(
            report["catalog"]["Repository"],
            json!(["repository:public"])
        );
        assert_eq!(report["catalog"]["Scorecard"], json!([card_id]));
        assert_eq!(
            report["scores"]["meta-scorecard"][&card_id]["evidence"]["defined"],
            json!(["Fixture evidence"])
        );
        assert_eq!(
            report["scores"]["private-evidence"][&card_id]["level"],
            "bronze"
        );
        assert!(report["scores"]["private-evidence"][&card_id]["evidence"].is_null());
        assert!(
            report["entities"]["repository:public"]["fields"]
                .get("internal")
                .is_none()
        );
        assert!(
            report["entities"]["repository:public"]["provenance"]
                .get("internal")
                .is_none()
        );
        assert_eq!(report["actions"], json!([]));
    }

    #[test]
    fn guest_children_require_public_publication_provenance() {
        let manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [],
            "connectors": [
                {"name": "public-feed", "package": "builtin:federation", "runtime": "in-image", "records": ["federated-repo"],
                    "config": {"githubOrg": {"organization": "demo", "reports": true, "publicOnly": true}}},
                {"name": "internal-feed", "package": "builtin:federation", "runtime": "in-image", "records": ["federated-repo"],
                    "config": {"githubOrg": {"organization": "demo", "reports": true}}}
            ]
        })).unwrap();
        let repo = |source: &str, provenance: &str| Entity {
            kind: "Repository".into(),
            fields: Map::from_iter([(
                "report".into(),
                json!({
                    "catalog": {"Package": ["package:published"]}, "actions": [{"name": "replace"}],
                    "children": [{"report": {"actions": [{"name": "deploy"}]}}]
                }),
            )]),
            provenance: BTreeMap::from([("report".into(), format!("connector:{provenance}"))]),
            inbound: BTreeMap::new(),
            records: vec![(source.into(), "federated-repo".into(), "1".into())],
        };
        let derived = Derived {
            entities: BTreeMap::from([
                (
                    "repository:public".into(),
                    repo("public-feed", "public-feed"),
                ),
                (
                    "repository:internal".into(),
                    repo("internal-feed", "internal-feed"),
                ),
                (
                    "repository:wrong".into(),
                    repo("internal-feed", "public-feed"),
                ),
            ]),
            ..Default::default()
        };
        let audience = Audience {
            subject: None,
            reader: Reader::default(),
            guest: true,
            groups: BTreeSet::new(),
            entities: derived
                .entities
                .keys()
                .map(|id| {
                    (
                        id.as_str(),
                        Visibility {
                            view: true,
                            details: false,
                        },
                    )
                })
                .collect(),
        };
        let publications = children(&manifest, &derived, Some(&audience));
        assert_eq!(publications.len(), 1);
        assert_eq!(publications[0]["key"], "repository:public");
        let report = &publications[0]["report"];
        assert_eq!(report["catalog"]["Package"], json!(["package:published"]));
        assert!(report.get("actions").is_none());
        assert!(report["children"][0]["report"].get("actions").is_none());
    }
}
