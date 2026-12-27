//! The portal's model as records: `kind`, `field` and `connector` (docs/design/scorecards-for-scorecards.md
//! §5). With `scorecard` and `rule` (meta.rs) they let a portal score every part of itself.
//!
//! Every record carries a content `hash` of its definition, so an assessment written against one
//! version of a kind, field or rule can be recognised as stale when the definition changes.

use crate::portal::Local;
use seikika_model::Manifest;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// The first 12 hex digits of the SHA-256 of `value`'s canonical JSON.
pub fn hash(value: &impl serde::Serialize) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// Where each kind's fields are read: `(kind, field) → [reader]`. Readers are rules and evidence of
/// scorecards on the kind, its computed fields, its tuple derivations and its CODEOWNERS authority;
/// fields of other kinds read through `inbound` lists count for every kind (an over-approximation:
/// a field is never wrongly called unused).
type Readers = BTreeMap<(String, String), BTreeSet<String>>;

/// Record that `who` reads, in `cel` evaluated over a `kind` entity, the fields it selects.
fn add(out: &mut Readers, m: &Manifest, kind: &str, cel: &str, who: String) {
    let Ok(a) = seikika_expr::analysis::analyse(cel) else {
        return;
    };
    // A namespaced read (`entity.meta.reviewState`) reads the folded field `meta.reviewState`.
    let namespaced = a.entity_paths.iter().map(|(ns, f)| format!("{ns}.{f}"));
    for f in a.fields.iter().cloned().chain(namespaced) {
        out.entry((kind.to_owned(), f))
            .or_default()
            .insert(who.clone());
    }
    if cel.contains("inbound") || a.identifiers.contains("paths") {
        let via = if a.identifiers.contains("paths") {
            "paths"
        } else {
            "inbound"
        };
        for k in &m.kinds {
            for f in a.selects.iter().filter(|f| k.fields.contains_key(*f)) {
                out.entry((k.name.clone(), f.clone()))
                    .or_default()
                    .insert(format!("{who} (via {via})"));
            }
        }
    }
}

fn readers(m: &Manifest) -> Readers {
    let mut out = Readers::new();
    for (sc, kind) in m.scorecards.iter().flat_map(|sc| {
        m.kinds
            .iter()
            .filter(move |k| sc.targets_kind(k))
            .map(move |k| (sc, k))
    }) {
        for r in &sc.rules {
            add(
                &mut out,
                m,
                &kind.name,
                &r.check,
                format!("rule {}/{}", sc.name, r.name),
            );
            if let Some(e) = &r.evidence {
                add(
                    &mut out,
                    m,
                    &kind.name,
                    e,
                    format!("evidence {}/{}", sc.name, r.name),
                );
            }
            if let Some(e) = &r.measure {
                add(
                    &mut out,
                    m,
                    &kind.name,
                    e,
                    format!("measure {}/{}", sc.name, r.name),
                );
            }
        }
        if let Some(a) = &sc.applies_to {
            add(&mut out, m, &kind.name, a, format!("appliesTo {}", sc.name));
        }
    }
    for k in &m.kinds {
        for (name, f) in &k.fields {
            if let Some(c) = &f.computed {
                add(
                    &mut out,
                    m,
                    &k.name,
                    c,
                    format!("computed {}.{name}", k.name),
                );
            }
            if let Some(a) = &f.authority {
                for read in [&a.claim, &a.rules] {
                    out.entry((k.name.clone(), read.clone()))
                        .or_default()
                        .insert(format!("authority {}.{name}", k.name));
                }
            }
        }
    }
    for t in m.authz.iter().flat_map(|a| &a.tuples) {
        if let seikika_model::manifest::TupleDerivation::Kind { kind, emit } = t {
            add(&mut out, m, kind, emit, format!("tuples {kind}"));
        }
    }
    out
}

/// Presence alone is insufficient for typed input. Empty collections, zero
/// and false are legitimate observations, but a blank identifier is not.
fn fixture_value(ty: &str, items: Option<&str>, value: &Value) -> bool {
    match ty {
        "string" | "ref" | "enum" => value.as_str().is_some_and(|s| !s.trim().is_empty()),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "list" => value.as_array().is_some_and(|values| {
            items.is_none_or(|item| values.iter().all(|v| fixture_value(item, None, v)))
        }),
        _ => false,
    }
}

/// Per kind: fixture entity ids and counts of usable values by declared field.
pub(crate) fn population(local: &Local) -> BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)> {
    let mut out: BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)> = BTreeMap::new();
    let kinds: BTreeMap<_, _> = local.manifest.kinds.iter().map(|k| (&k.name, k)).collect();
    for (id, e) in &local.derived.entities {
        let slot = out.entry(e.kind.clone()).or_default();
        slot.0.push(id.clone());
        let Some(k) = kinds.get(&e.kind) else {
            continue;
        };
        for (name, f) in &k.fields {
            let value = match f.namespace.as_deref() {
                Some(ns) => e
                    .fields
                    .get(ns)
                    .and_then(|obj| obj.get(name.strip_prefix(ns)?.strip_prefix('.')?)),
                None => e.fields.get(name),
            };
            if value.is_some_and(|v| {
                fixture_value(&f.ty, f.items.as_deref(), v)
                    && (f.ty != "enum"
                        || f.values
                            .as_ref()
                            .is_some_and(|options| options.iter().any(|opt| v == opt)))
            }) {
                *slot.1.entry(name.clone()).or_default() += 1;
            }
        }
    }
    out
}

fn field_record(
    portal: &str,
    kind: &str,
    name: &str,
    f: &seikika_model::manifest::Field,
    described: bool,
    ctx: &Ctx,
) -> Value {
    let shipped = ctx.evidence.field(kind, name, f).map(|e| e.fixture);
    let read: Vec<&String> = ctx
        .readers
        .get(&(kind.to_owned(), name.to_owned()))
        .into_iter()
        .flatten()
        .collect();
    let k = ctx.m.kinds.iter().find(|k| k.name == kind);
    let sources: Vec<&String> = k
        .map(|k| {
            k.sources
                .fields
                .get(name)
                .unwrap_or(&k.sources.default)
                .iter()
                .collect()
        })
        .unwrap_or_default();
    let (entities, with) = ctx
        .pop
        .get(kind)
        .map(|(ids, f)| (ids.len() as u64, f.get(name).copied().unwrap_or(0)))
        .unwrap_or((0, 0));
    // A field a package ships counts as populated where the package's own fixtures populate it.
    let (entities, with) = match shipped {
        Some((e, w)) if w > with => (e, w),
        _ => (entities, with),
    };
    json!({
        "portal": portal, "kind": kind, "name": name, "type": f.ty, "described": described,
        "computed": f.computed.is_some(), "sources": if f.computed.is_some() { vec![] } else { sources },
        "opaque": f.ty == "object" || (f.ty == "list" && f.items.as_deref() == Some("object")),
        "readBy": read, "fixture": {"entities": entities, "withValue": with}, "hash": hash(f),
        // Size and loops of a computed field's CEL, scored like a rule's check (meta-field), so
        // moving logic out of a rule into a computed field doesn't hide it.
        "computedCel": f.computed.as_deref().and_then(|c| seikika_expr::analysis::analyse(c).ok())
            .map(|a| json!({"nodes": a.nodes, "loops": a.comprehension_depth})),
    })
}

struct Ctx<'a> {
    m: &'a Manifest,
    evidence: &'a crate::package_evidence::Evidence,
    readers: Readers,
    pop: BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)>,
}

fn kind_record(
    portal: &str,
    k: &seikika_model::manifest::Kind,
    described_fields: usize,
    ctx: &Ctx,
    tested_entities: &BTreeSet<String>,
) -> Value {
    let ids = ctx
        .pop
        .get(&k.name)
        .map(|p| p.0.clone())
        .unwrap_or_default();
    let shipped = ctx.evidence.kind(k);
    let tested =
        ids.iter().any(|id| tested_entities.contains(id)) || shipped.is_some_and(|e| e.tested);
    let fixture_entities = ids.len().max(shipped.map_or(0, |e| e.fixture_entities));
    let scorecards: Vec<&String> = ctx
        .m
        .scorecards
        .iter()
        .filter(|s| s.targets_kind(k))
        .map(|s| &s.name)
        .collect();
    let related_in: Vec<String> = ctx
        .m
        .kinds
        .iter()
        .flat_map(|o| {
            o.relations
                .iter()
                .filter(|(_, r)| r.to.contains(&k.name))
                .map(move |(n, _)| format!("{}.{n}", o.name))
        })
        .collect();
    json!({
        "portal": portal, "name": k.name, "described": model_description(&k.name, &k.description),
        "fields": k.fields.len(), "fieldsDescribed": described_fields,
        "identityFrom": k.identity_from, "scorecards": scorecards, "relationsOut": k.relations.keys().collect::<Vec<_>>(),
        "relationsIn": related_in, "fixtureEntities": fixture_entities, "tested": tested, "hash": hash(k),
        "owner": k.owner,
        // Fields people read and fill; computed ones are derived, so they don't clutter input.
        "ownFields": k.fields.values().filter(|f| f.computed.is_none()).count(),
    })
}

fn connector_record(
    portal: &str,
    c: &seikika_model::manifest::Connector,
    local: &Local,
    shipped: usize,
) -> Value {
    let mapped: BTreeSet<&str> = local
        .manifest
        .kinds
        .iter()
        .flat_map(|k| &k.map)
        // A map rule maps a record only if it reads it: `set: "{}"` with no relation from the
        // record keeps the record unused, whatever `from` says.
        .filter(|r| r.set.contains("record") || r.relations.values().any(|v| v.contains("record")))
        .filter_map(|r| {
            r.from
                .split_once('/')
                .filter(|(conn, _)| *conn == c.name)
                .map(|(_, kind)| kind)
        })
        // Documents carry a record's text to an entity without making it a field.
        .chain(
            local
                .manifest
                .kinds
                .iter()
                .flat_map(|k| &k.documents)
                .map(|rule| rule.from_parts())
                .filter(|(connector, _)| *connector == "*" || *connector == c.name)
                .map(|(_, kind)| kind),
        )
        .collect();
    let freshness: BTreeSet<&str> = c.freshness.keys().map(String::as_str).collect();
    // Package evidence is credited only for an identical interface with every kind retained.
    let counts = local.fixture_records.get(&c.name);
    let missing: Vec<_> = c
        .records
        .iter()
        .filter(|kind| {
            shipped == 0
                && counts
                    .and_then(|by_kind| by_kind.get(*kind))
                    .copied()
                    .unwrap_or_default()
                    == 0
        })
        .collect();
    let fixtures: usize = counts
        .into_iter()
        .flat_map(|counts| c.records.iter().filter_map(|kind| counts.get(kind)))
        .sum();
    json!({
        "portal": portal, "name": c.name, "runtime": c.runtime, "package": c.package, "records": c.records,
        "unmapped": c.records.iter().filter(|r| !mapped.contains(r.as_str())).collect::<Vec<_>>(),
        "withoutFreshness": c.records.iter().filter(|r| !freshness.contains(r.as_str())).collect::<Vec<_>>(),
        "refreshable": c.refresh.iter()
            .filter(|(_, modes)| modes.iter().any(|mode| mode == "external_ids"))
            .map(|(kind, _)| kind).collect::<Vec<_>>(),
        "withoutFixtures": missing, "fixtureRecords": fixtures.max(shipped), "hash": connector_hash(c),
    })
}

/// A connector's hash, of what its portal declares. The `federation.children` connector's `root`
/// is where this machine keeps the clones (`federation::clones_dir`), which differs between a
/// `report` and a `serve` of the same portal, so it is left out.
fn connector_hash(c: &seikika_model::manifest::Connector) -> String {
    if c.name != seikika_model::federation::CONNECTOR {
        return hash(c);
    }
    let mut declared = serde_json::to_value(c).unwrap_or_default();
    if let Some(config) = declared.get_mut("config").and_then(Value::as_object_mut) {
        config.remove("root");
    }
    hash(&declared)
}

/// Source is determined by the loader after local precedence, never by a document field.
pub(crate) struct AssessmentUse {
    pub(crate) doc: Value,
    current: bool,
    pub(crate) package: bool,
}

/// Valid assessments, each with whether it answers the current version of its rubric. Omit
/// ambiguous subjects entirely when more than one file claims the same rubric and entity.
pub(crate) fn valid_assessments(local: &Local) -> Vec<AssessmentUse> {
    let mut subjects = BTreeMap::new();
    for (path, doc) in crate::assess::assessment_files(&local.root, &local.manifest)
        .into_iter()
        .filter_map(|(path, doc)| doc.ok().map(|d| (path, d)))
    {
        let valid = seikika_api::assess::problems(&local.manifest, &doc).is_empty();
        let key = seikika_connect::assessment::external_id(&doc);
        let rubric = local
            .manifest
            .rubrics
            .iter()
            .find(|r| doc["rubric"] == r.name.as_str());
        let doc = rubric.map_or(doc.clone(), |r| {
            seikika_connect::assessment::canonical(r, &doc)
        });
        let current =
            rubric.is_some_and(|r| seikika_connect::assessment::due_criteria(r, &doc).is_empty());
        subjects
            .entry(key)
            .and_modify(|value| *value = None)
            .or_insert(valid.then_some(AssessmentUse {
                doc,
                current,
                package: path.starts_with("package:"),
            }));
    }
    subjects.into_values().flatten().collect()
}

/// How often the children of one parent got the same verdict, for a rubric whose kind has a to-one
/// relation: `(parent kind, percent of (parent, criterion) pairs where every assessed child
/// agrees)`. Only parents with two or more assessed children count, and only the rubric's current
/// criteria; stale assessments count, since grain changes slowly (docs/design/root-findings.md
/// §3.3). `None` when the kind has no to-one parent or no parent has two assessed children.
pub(crate) fn roll_up_agreement(
    m: &Manifest,
    d: &seikika_derive::Derived,
    r: &seikika_model::manifest::Rubric,
    docs: &[Value],
) -> Option<(String, Option<u64>)> {
    let kind = m.kinds.iter().find(|k| k.name == r.kind)?;
    let (rel, parent_kind) = kind
        .relations
        .iter()
        .find(|(_, rel)| !rel.is_many())
        .map(|(name, rel)| (name, &rel.to))?;
    let verdicts: BTreeMap<&str, &Value> = docs
        .iter()
        .filter(|doc| doc["rubric"] == r.name.as_str())
        .filter_map(|doc| Some((doc["entity"].as_str()?, &doc["verdicts"])))
        .collect();
    let verdict = |entity: &str, criterion: &str| {
        verdicts.get(entity).and_then(|vs| {
            vs.as_array()?
                .iter()
                .find(|v| v["criterion"] == criterion)
                .and_then(|v| v["verdict"].as_str())
        })
    };
    let (mut pairs, mut agreeing) = (0u64, 0u64);
    for parent in d
        .entities
        .values()
        .filter(|e| parent_kind.contains(&e.kind))
    {
        let children: Vec<&String> = parent
            .inbound
            .get(rel)
            .into_iter()
            .flatten()
            .filter(|c| verdicts.contains_key(c.as_str()))
            .collect();
        if children.len() < 2 {
            continue;
        }
        for c in &r.criteria {
            let seen: BTreeSet<_> = children.iter().map(|e| verdict(e, &c.name)).collect();
            pairs += 1;
            agreeing += u64::from(seen.len() == 1);
        }
    }
    Some((
        parent_kind.label(),
        (pairs > 0).then(|| agreeing * 100 / pairs),
    ))
}

/// One line per rubric whose kind has a to-one parent, with how often siblings agree, for the
/// root brief: a rubric at or above the meta-scoring package's `rollUpAgreement` is a candidate to
/// judge at its parent instead (docs/design/root-findings.md §3.3). Read the same documents as
/// the rest of the brief, including when both graph and assessments were captured together.
pub(crate) fn roll_ups(
    files: &[(String, Result<Value, String>)],
    m: &Manifest,
    d: &seikika_derive::Derived,
) -> Vec<String> {
    let docs: Vec<Value> = files
        .iter()
        .filter_map(|(_, doc)| doc.as_ref().ok())
        .filter(|doc| seikika_api::assess::problems(m, doc).is_empty())
        .cloned()
        .collect();
    m.rubrics
        .iter()
        .filter_map(|r| {
            let (parent, agreement) = roll_up_agreement(m, d, r, &docs)?;
            Some(match agreement {
                Some(p) => format!(
                    "{} → {parent}: siblings agree on {p}% of (parent, criterion) pairs",
                    r.name
                ),
                None => format!("{} → {parent}: no parent has two assessed children", r.name),
            })
        })
        .collect()
}

/// Report the rubric's usage and whether each criterion has a passing and a failing example.
fn rubric_record(
    portal: &str,
    r: &seikika_model::manifest::Rubric,
    docs: &[AssessmentUse],
) -> Value {
    let used: Vec<_> = docs
        .iter()
        .filter(|d| d.doc["rubric"] == r.name.as_str())
        .collect();
    let imported = used.iter().filter(|d| d.package).count();
    let local = used.len() - imported;
    // Discrimination is shown by the rubric's own fixtures, not by how real subjects happen to
    // score: a standard whose subjects all pass is a success, not a weaker rubric. An example
    // counts when its case describes a subject and its reason says why it lands on that side, so
    // a pair of tokens such as "good" and "bad" does not.
    let one_sided: Vec<_> = r
        .criteria
        .iter()
        .filter(|c| !contrasting_examples(c))
        .map(|c| &c.name)
        .collect();
    json!({
        "portal": portal, "name": r.name, "kind": r.kind, "subject": r.subject(),
        "described": filled(&r.description),
        "criteria": r.criteria.iter().map(|c| &c.name).collect::<Vec<_>>(),
        "unguided": r.criteria.iter().filter(|c| !guides(&c.guidance)).map(|c| &c.name).collect::<Vec<_>>(),
        // Every committed assessment is a use and a future re-assessment; only those on the current
        // rubric say how its criteria behave, so the two counts differ after an edit.
        "assessments": local, "packageAssessments": imported,
        "currentAssessments": used.iter().filter(|d| !d.package && d.current).count(), "oneSided": one_sided, "hash": hash(r),
        // What re-assessing every subject it has judged costs, in verdicts: the measured scope
        // (its committed assessments) times its criteria (docs/design/meta-standards.md B7).
        "refreshVerdicts": local * r.criteria.len(),
    })
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` date, or `None` when it doesn't parse.
pub(crate) fn day_number(ymd: &str) -> Option<i64> {
    let mut parts = ymd.splitn(3, '-').map(str::parse::<i64>);
    let (y, m, d) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil, the inverse of seikika_derive::utc_ymd_today.
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// A track: what it is for, and the scorecards and campaigns that name it.
fn track_record(portal: &str, t: &seikika_model::manifest::Track, m: &Manifest) -> Value {
    let scorecards: Vec<&String> = m
        .scorecards
        .iter()
        .filter(|s| s.track.as_deref() == Some(t.name.as_str()))
        .map(|s| &s.name)
        .collect();
    let campaigns: Vec<&seikika_model::manifest::Campaign> = m
        .campaigns
        .iter()
        .filter(|c| c.track.as_deref() == Some(t.name.as_str()))
        .collect();
    // Open: neither a draft nor closed with `status: ended`. Dates are left out on purpose, so
    // the count is the same on every day the manifest is.
    let open: Vec<&String> = campaigns
        .iter()
        .filter(|c| !c.draft && c.status.as_deref() != Some("ended"))
        .map(|c| &c.name)
        .collect();
    json!({
        "portal": portal, "name": t.name, "title": t.title, "owner": t.owner,
        "described": filled(&t.description), "links": t.links.len(),
        "scorecards": scorecards, "campaigns": campaigns.iter().map(|c| &c.name).collect::<Vec<_>>(),
        "openCampaigns": open, "hash": hash(t),
    })
}

/// A campaign: who owns it, its dates and length, and how far past its end it is today.
fn campaign_record(portal: &str, c: &seikika_model::manifest::Campaign, today: &str) -> Value {
    let start = c.start.as_deref().and_then(day_number);
    let end = c.end.as_deref().and_then(day_number);
    let days = start.zip(end).map(|(s, e)| e - s);
    // The only fact that reads the clock: health-campaign is advisory, so it never moves the
    // ratchet, and the deterministic meta-campaign card doesn't read it.
    let past_end = end.zip(day_number(today)).map(|(e, now)| (now - e).max(0));
    json!({
        "portal": portal, "name": c.name, "title": c.title, "owner": c.owner, "track": c.track,
        "described": filled(&c.description), "start": c.start, "end": c.end, "days": days,
        "intermediateMilestones": c.milestones.iter().filter(|m| m.target_percent > 0 && m.target_percent < c.target_percent()).count(),
        "milestones": c.milestones.len(), "includes": c.includes.len(),
        "targetPercent": c.target_percent(), "draft": c.draft, "declaredStatus": c.status,
        "daysPastEnd": past_end, "hash": hash(c),
    })
}

/// An action the portal offers: what it acts on, who may run it, how it runs and whether its
/// result is verified (docs/design/reserved-kinds.md §3.3).
fn action_record(portal: &str, a: &seikika_model::manifest::Action, m: &Manifest) -> Value {
    let inputs: Vec<&String> = a
        .inputs
        .get("properties")
        .and_then(Value::as_object)
        .map(|p| p.keys().collect())
        .unwrap_or_default();
    json!({
        "portal": portal, "name": a.name, "kind": a.kind, "scope": a.scope,
        "description": a.description, "owner": m.portal.owner, "permission": a.permission,
        "approval": a.approval, "executor": a.executor.get("type"), "inputs": inputs,
        "preconditions": a.preconditions,
        "context": a.context.values().map(|c| &c.kind).collect::<Vec<_>>(),
        "verified": a.expect.is_some() && a.unverified != Some(true),
        "postcondition": a.expect.as_ref().map(|e| &e.postcondition),
        "hash": hash(a),
    })
}

/// A description or guidance counts only when it has text: `description: ""` or `guidance: " "`
/// is the cheapest way to game a `described` or `guided` rule.
pub(crate) fn filled(text: &Option<String>) -> bool {
    text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

fn normalized_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(['.', ':', '!'])
        .trim_end()
        .to_lowercase()
}

fn model_description(name: &str, description: &Option<String>) -> bool {
    description.as_deref().is_some_and(|text| {
        let key = normalized_text(text);
        !matches!(
            key.as_str(),
            "" | "todo" | "tbd" | "information" | "description" | "field value" | "value"
        ) && key != normalized_text(name)
            && key != format!("{} value", normalized_text(name))
    })
}

/// A copied definition cannot distinguish siblings. Reject every copy so the
/// result is independent of traversal order and agrees on Field and Kind.
fn described_fields(k: &seikika_model::manifest::Kind) -> BTreeSet<&str> {
    let mut unique = BTreeMap::new();
    for (name, field) in &k.fields {
        if model_description(name, &field.description) {
            // Independent extensions can legitimately use the same definition.
            let key = (
                field.namespace.as_deref(),
                normalized_text(field.description.as_deref().unwrap_or_default()),
            );
            unique
                .entry(key)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(name.as_str()));
        }
    }
    unique.into_values().flatten().collect()
}

fn contrasting_examples(c: &seikika_model::manifest::Criterion) -> bool {
    let mut labels = BTreeMap::new();
    let mut supported = BTreeSet::new();
    for e in &c.examples {
        let verdict = e.verdict.as_str();
        if !matches!(verdict, "pass" | "fail") {
            continue;
        }
        let key = normalized_text(&e.case);
        if labels.insert(key, verdict).is_some_and(|v| v != verdict) {
            return false;
        }
        if illustrates(&e.case, e.reason.as_deref()) {
            supported.insert(verdict);
        }
    }
    supported.len() == 2
}

/// Guidance that tells assessors when to give a verdict: at least ten words, an outcome as a word
/// (fail, pass or unsure, not "failure"), and a condition (`when`, `if`, `unless`, or "and name"),
/// so a blank line, a restated question or "Fail when the answer is no." doesn't count as guided.
/// Words an example's `case` and `reason` need to count toward `discriminates`. The shortest
/// examples in Seikika's own rubrics were an 8-word case and a 3-word reason (thresholds.md §2).
const EXAMPLE_CASE_WORDS: usize = 8;
const EXAMPLE_REASON_WORDS: usize = 3;

/// Whether a rubric example describes a subject and says why it gets its verdict.
fn illustrates(case: &str, reason: Option<&str>) -> bool {
    case.split_whitespace().count() >= EXAMPLE_CASE_WORDS
        && reason.is_some_and(|r| r.split_whitespace().count() >= EXAMPLE_REASON_WORDS)
}

fn guides(text: &Option<String>) -> bool {
    static OUTCOME: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static CONDITION: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let outcome = OUTCOME.get_or_init(|| {
        regex::Regex::new(r"(?i)\b(fail|fails|pass|passes|unsure)\b").expect("valid regex")
    });
    let condition = CONDITION.get_or_init(|| {
        regex::Regex::new(r"(?i)\b(when|if|unless|and name)\b").expect("valid regex")
    });
    text.as_deref().is_some_and(|t| {
        t.split_whitespace().count() >= 10 && outcome.is_match(t) && condition.is_match(t)
    })
}

/// `kind` and `field` records for the portal's kinds.
fn kind_records(
    portal: &str,
    ctx: &Ctx,
    tested_entities: &BTreeSet<String>,
) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    for k in &ctx.m.kinds {
        // A reserved kind is the core's, the same in every portal (D01M91JBXQ58ZQ5ECCKPE4DJB9W):
        // only the namespaced fields this portal's extensions add to it are the portal's.
        let described = described_fields(k);
        if !k.reserved {
            out.push((
                "kind".into(),
                format!("kind:{portal}/{}", k.name),
                kind_record(portal, k, described.len(), ctx, tested_entities),
            ));
        }
        for (name, f) in k
            .fields
            .iter()
            .filter(|(_, f)| !k.reserved || f.namespace.is_some())
        {
            out.push((
                "field".into(),
                format!("field:{portal}/{}.{name}", k.name),
                field_record(
                    portal,
                    &k.name,
                    name,
                    f,
                    described.contains(name.as_str()),
                    ctx,
                ),
            ));
        }
    }
    out
}

/// `kind`, `field`, `rubric`, `track`, `campaign`, `action` and `connector` records for a loaded
/// portal.
pub fn records(
    local: &Local,
    tested_entities: &BTreeSet<String>,
    evidence: &crate::package_evidence::Evidence,
) -> Vec<(String, String, Value)> {
    let m = &local.manifest;
    let portal = m.portal.name.as_str();
    let ctx = Ctx {
        m,
        evidence,
        readers: readers(m),
        pop: population(local),
    };
    let mut out = kind_records(portal, &ctx, tested_entities);
    let docs = valid_assessments(local);
    for r in &m.rubrics {
        out.push((
            "rubric".into(),
            format!("rubric:{portal}/{}", r.name),
            rubric_record(portal, r, &docs),
        ));
    }
    for t in &m.tracks {
        out.push((
            "track".into(),
            format!("track:{portal}/{}", t.name),
            track_record(portal, t, m),
        ));
    }
    let today = seikika_derive::utc_ymd_today();
    for c in &m.campaigns {
        out.push((
            "campaign".into(),
            format!("campaign:{portal}/{}", c.name),
            campaign_record(portal, c, &today),
        ));
    }
    for a in &m.actions {
        out.push((
            "action".into(),
            format!("action:{portal}/{}", a.name),
            action_record(portal, a, m),
        ));
    }
    // The core's own connectors feed every portal the same way; they are not the portal's.
    for c in m.connectors.iter().filter(|c| !c.reserved) {
        out.push((
            "connector".into(),
            format!("connector:{portal}/{}", c.name),
            connector_record(portal, c, local, evidence.connector(c)),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    /// Two layers of two assessed stages each, judged on two criteria: the first layer's stages
    /// agree on one criterion, the second's on both, so 3 of 4 (parent, criterion) pairs agree.
    #[test]
    fn roll_up_agreement_counts_pairs_where_every_sibling_agrees() {
        use serde_json::json;
        let m: seikika_model::Manifest = serde_norway::from_str(
            r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, owner: group:a, seikika: "0.1"}
kinds:
  - {name: Layer, identityFrom: [connector:c], fields: {}, sources: {default: [connector:c]}}
  - name: Stage
    identityFrom: [connector:c]
    fields: {}
    relations: {stageOf: {to: Layer}}
    sources: {default: [connector:c]}
rubrics:
  - name: q
    kind: Stage
    criteria:
    - {name: a, question: A?}
    - {name: b, question: B?}
"#,
        )
        .unwrap();
        let mut d = seikika_derive::Derived::default();
        for (layer, stages) in [("l1", ["s1", "s2"]), ("l2", ["s3", "s4"])] {
            let mut e = seikika_derive::Entity {
                kind: "Layer".into(),
                fields: Default::default(),
                provenance: Default::default(),
                inbound: Default::default(),
                records: vec![],
            };
            e.inbound.insert(
                "stageOf".into(),
                stages.iter().map(|s| (*s).to_owned()).collect(),
            );
            d.entities.insert(layer.into(), e);
        }
        let doc = |entity: &str, a: &str, b: &str| {
            json!({"rubric": "q", "entity": entity, "verdicts": [
                {"criterion": "a", "verdict": a}, {"criterion": "b", "verdict": b}]})
        };
        let docs = [
            doc("s1", "pass", "pass"),
            doc("s2", "pass", "fail"),
            doc("s3", "fail", "unsure"),
            doc("s4", "fail", "unsure"),
        ];
        assert_eq!(
            super::roll_up_agreement(&m, &d, &m.rubrics[0], &docs),
            Some(("Layer".into(), Some(75)))
        );
        // One assessed child per parent says nothing about agreement.
        assert_eq!(
            super::roll_up_agreement(&m, &d, &m.rubrics[0], &docs[..1]),
            Some(("Layer".into(), None))
        );
    }

    #[test]
    fn blank_text_is_not_a_description() {
        assert!(super::filled(&Some("What it is.".into())));
        assert!(!super::filled(&Some(String::new())));
        assert!(!super::filled(&Some("  \n".into())));
        assert!(!super::filled(&None));
    }

    #[test]
    fn model_descriptions_reject_placeholders_and_repeated_names() {
        for text in [" ", "TBD.", "TODO:", "  Name. "] {
            assert!(
                !super::model_description("name", &Some(text.into())),
                "{text:?}"
            );
        }
        assert!(super::model_description(
            "name",
            &Some("Display name.".into())
        ));
    }

    #[test]
    fn typed_fixtures_reject_blank_or_mistyped_values_but_count_zero() {
        use super::fixture_value;
        use serde_json::json;
        assert!(!fixture_value("string", None, &json!("  ")));
        assert!(!fixture_value("integer", None, &json!("42")));
        assert!(!fixture_value("list", Some("string"), &json!(["ok", 3])));
        assert!(fixture_value("integer", None, &json!(0)));
        assert!(fixture_value("boolean", None, &json!(false)));
        assert!(fixture_value("list", Some("string"), &json!([])));
    }

    #[test]
    fn sibling_descriptions_must_distinguish_the_fields() {
        let mut k: seikika_model::manifest::Kind = serde_json::from_value(serde_json::json!({
            "name":"Timer", "identityFrom":[], "sources":{"default":[]},
            "fields":{"start":{"type":"integer","description":"Clock reading."},
                      "end":{"type":"integer","description":" CLOCK   reading!"},
                      "duration":{"type":"integer","description":"Field value."}}
        }))
        .unwrap();
        assert!(super::described_fields(&k).is_empty());
        k.fields.get_mut("end").unwrap().description = Some("Stop time in UTC seconds.".into());
        k.fields.get_mut("duration").unwrap().description = Some("Elapsed milliseconds.".into());
        assert_eq!(super::described_fields(&k).len(), 3);
    }

    #[test]
    fn opposing_labels_need_distinct_cases_even_with_a_good_pair() {
        let mut c: seikika_model::manifest::Criterion = serde_json::from_value(serde_json::json!({
            "name":"restore", "question":"Can we recover?",
            "examples":[
                {"case":"A restore recovered every file with its original checksum.", "reason":"Every file matches.", "verdict":"pass"},
                {"case":"A restore omitted the last file in the archive.", "reason":"A file vanished.", "verdict":"fail"}]
        })).unwrap();
        assert!(super::contrasting_examples(&c));
        let mut conflict = c.examples[1].clone();
        conflict.case = "a restore  RECOVERED every file with its original checksum".into();
        c.examples.push(conflict);
        assert!(!super::contrasting_examples(&c));
    }

    #[test]
    fn milestones_must_mark_progress_before_the_goal() {
        let c = serde_json::from_value(serde_json::json!({
            "name":"delivery", "owner":"group:x", "includes":[], "targetPercent":80,
            "milestones":[{"name":"zero","targetPercent":0},{"name":"goal","targetPercent":80},
                          {"name":"beyond","targetPercent":90},{"name":"half","targetPercent":40}]
        }))
        .unwrap();
        let record = super::campaign_record("demo", &c, "2026-01-01");
        assert_eq!(record["milestones"], 4);
        assert_eq!(record["intermediateMilestones"], 1);
    }

    #[test]
    fn day_numbers_count_days() {
        assert_eq!(super::day_number("1970-01-01"), Some(0));
        assert_eq!(
            super::day_number("2026-12-31")
                .zip(super::day_number("2026-11-01"))
                .map(|(e, s)| e - s),
            Some(60)
        );
        assert_eq!(
            super::day_number("2024-03-01")
                .zip(super::day_number("2024-02-01"))
                .map(|(e, s)| e - s),
            Some(29)
        );
        assert_eq!(super::day_number("2026-13-01"), None);
        assert_eq!(super::day_number("soon"), None);
        let today = seikika_derive::utc_ymd_today();
        assert!(super::day_number(&today).is_some_and(|d| d > 20_000));
    }

    /// Why judging rubrics terminates (D01M8XJEK8YFTC5R51AKQA6P33X): an assessment of a rubric
    /// moves only its unhashed counts, never the hash its subject is pinned to, so writing one,
    /// even the rubric for rubrics judging itself, makes no assessment due.
    #[test]
    fn assessing_a_rubric_leaves_its_hash_alone() {
        let rubric: seikika_model::manifest::Rubric = serde_json::from_value(serde_json::json!({
            "name": "rubric-quality", "kind": "Rubric", "description": "Judges rubrics.",
            "criteria": [{"name": "answerable", "question": "Could two assessors agree?"}]
        }))
        .unwrap();
        let assessment = serde_json::json!({
            "rubric": "rubric-quality", "entity": "rubric:seikika/rubric-quality",
            "verdicts": [{"criterion": "answerable", "verdict": "fail"}]
        });
        let own = seikika_api::assess::rubric_hash(&rubric);
        let before = super::rubric_record("seikika", &rubric, &[]);
        let after = super::rubric_record(
            "seikika",
            &rubric,
            &[super::AssessmentUse {
                doc: assessment,
                current: true,
                package: false,
            }],
        );
        assert_eq!(before["hash"], after["hash"]);
        assert_eq!(seikika_api::assess::rubric_hash(&rubric), own);
        assert_eq!(
            (before["assessments"].clone(), after["assessments"].clone()),
            (0.into(), 1.into())
        );
        assert_eq!(after["refreshVerdicts"], 1);
    }

    #[test]
    fn guidance_must_say_what_fails() {
        assert!(super::guides(&Some(
            "Fail when an empty doc comment, a renamed item or a trivial test would pass it."
                .into()
        )));
        assert!(!super::guides(&Some("Fail when the answer is no.".into())));
        assert!(!super::guides(&Some(
            "Consider each failure mode and compass bearing of the rule in turn.".into()
        )));
        assert!(!super::guides(&Some(String::new())));
        assert!(!super::guides(&Some("Is the rule good?".into())));
        assert!(!super::guides(&Some(
            "Consider the rule and its intent carefully.".into()
        )));
    }
}
