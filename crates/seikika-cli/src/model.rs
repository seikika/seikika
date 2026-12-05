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
    if cel.contains("inbound") {
        for k in &m.kinds {
            for f in a.selects.iter().filter(|f| k.fields.contains_key(*f)) {
                out.entry((k.name.clone(), f.clone()))
                    .or_default()
                    .insert(format!("{who} (via inbound)"));
            }
        }
    }
}

fn readers(m: &Manifest) -> Readers {
    let mut out = Readers::new();
    for sc in &m.scorecards {
        for r in &sc.rules {
            add(
                &mut out,
                m,
                &sc.kind,
                &r.check,
                format!("rule {}/{}", sc.name, r.name),
            );
            if let Some(e) = &r.evidence {
                add(
                    &mut out,
                    m,
                    &sc.kind,
                    e,
                    format!("evidence {}/{}", sc.name, r.name),
                );
            }
            if let Some(e) = &r.measure {
                add(
                    &mut out,
                    m,
                    &sc.kind,
                    e,
                    format!("measure {}/{}", sc.name, r.name),
                );
            }
        }
        if let Some(a) = &sc.applies_to {
            add(&mut out, m, &sc.kind, a, format!("appliesTo {}", sc.name));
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

/// Per kind: fixture entity ids, and per field how many of them have a value.
fn population(local: &Local) -> BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)> {
    let mut out: BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)> = BTreeMap::new();
    // Each kind's extension namespaces, whose values are objects of their own fields.
    let namespaces: BTreeSet<(&str, &str)> = local
        .manifest
        .kinds
        .iter()
        .flat_map(|k| {
            k.fields
                .values()
                .filter_map(|f| f.namespace.as_deref())
                .map(|ns| (k.name.as_str(), ns))
        })
        .collect();
    for (id, e) in &local.derived.entities {
        let slot = out.entry(e.kind.clone()).or_default();
        slot.0.push(id.clone());
        for (f, v) in &e.fields {
            // An extension namespace is an object of its own fields, counted as `ns.field`.
            match v {
                Value::Object(ns) if namespaces.contains(&(e.kind.as_str(), f.as_str())) => {
                    for name in ns.iter().filter(|(_, v)| !v.is_null()).map(|(n, _)| n) {
                        *slot.1.entry(format!("{f}.{name}")).or_default() += 1;
                    }
                }
                Value::Null => {}
                _ => *slot.1.entry(f.clone()).or_default() += 1,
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
    ctx: &Ctx,
) -> Value {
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
    json!({
        "portal": portal, "kind": kind, "name": name, "type": f.ty, "described": model_description(name, &f.description),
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
    readers: Readers,
    pop: BTreeMap<String, (Vec<String>, BTreeMap<String, u64>)>,
}

fn kind_record(
    portal: &str,
    k: &seikika_model::manifest::Kind,
    ctx: &Ctx,
    tested_entities: &BTreeSet<String>,
) -> Value {
    let ids = ctx
        .pop
        .get(&k.name)
        .map(|p| p.0.clone())
        .unwrap_or_default();
    let tested = ids.iter().any(|id| tested_entities.contains(id));
    let scorecards: Vec<&String> = ctx
        .m
        .scorecards
        .iter()
        .filter(|s| s.kind == k.name)
        .map(|s| &s.name)
        .collect();
    let related_in: Vec<String> = ctx
        .m
        .kinds
        .iter()
        .flat_map(|o| {
            o.relations
                .iter()
                .filter(|(_, r)| r.to == k.name)
                .map(move |(n, _)| format!("{}.{n}", o.name))
        })
        .collect();
    json!({
        "portal": portal, "name": k.name, "described": model_description(&k.name, &k.description),
        "fields": k.fields.len(), "fieldsDescribed": k.fields.iter().filter(|(name, f)| model_description(name, &f.description)).count(),
        "identityFrom": k.identity_from, "scorecards": scorecards, "relationsOut": k.relations.keys().collect::<Vec<_>>(),
        "relationsIn": related_in, "fixtureEntities": ids.len(), "tested": tested, "hash": hash(k),
        "owner": k.owner,
        // Fields people read and fill; computed ones are derived, so they don't clutter input.
        "ownFields": k.fields.values().filter(|f| f.computed.is_none()).count(),
    })
}

fn connector_record(portal: &str, c: &seikika_model::manifest::Connector, local: &Local) -> Value {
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
        .collect();
    let freshness: BTreeSet<&str> = c.freshness.keys().map(String::as_str).collect();
    let fixtures: usize = local
        .fixture_records
        .get(&c.name)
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
        "fixtureRecords": fixtures, "hash": hash(c),
    })
}

/// Valid assessments, each with whether it answers the current version of its rubric. Omit
/// ambiguous subjects entirely when more than one file claims the same rubric and entity.
pub(crate) fn valid_assessments(local: &Local) -> Vec<(Value, bool)> {
    let hashes: BTreeMap<_, _> = local
        .manifest
        .rubrics
        .iter()
        .map(|r| {
            (
                r.name.as_str(),
                (seikika_api::assess::rubric_hash(r), r.require_rubric_hash),
            )
        })
        .collect();
    let mut subjects = BTreeMap::new();
    for doc in crate::assess::assessment_files(&local.root, &local.manifest)
        .into_iter()
        .filter_map(|(_, doc)| doc.ok())
    {
        let valid = seikika_api::assess::problems(&local.manifest, &doc).is_empty();
        let key = seikika_connect::assessment::external_id(&doc);
        let current = hashes
            .get(doc["rubric"].as_str().unwrap_or_default())
            .is_some_and(|(expected, required)| {
                doc["rubricHash"]
                    .as_str()
                    .map_or(!required, |hash| expected == hash)
            });
        subjects
            .entry(key)
            .and_modify(|value| *value = None)
            .or_insert(valid.then_some((doc, current)));
    }
    subjects.into_values().flatten().collect()
}

/// Include only valid, unambiguous assessments on the current rubric.
fn assessments(local: &Local) -> Vec<Value> {
    valid_assessments(local)
        .into_iter()
        .filter_map(|(doc, current)| current.then_some(doc))
        .collect()
}

/// Valid committed assessments per rubric, whichever version of the rubric they answered: each is a
/// use of the rubric and a re-assessment its next refresh pays for.
pub(crate) fn committed(local: &Local) -> BTreeMap<String, usize> {
    crate::standards_graph::tallies(local)
        .into_iter()
        .map(|(rubric, (n, _))| (rubric, n))
        .collect()
}

/// The definition hash of the rubric named `name`, when the manifest declares it: the hash a
/// review card compares each assessment's `rubricHash` against.
pub(crate) fn review_rubric_hash(m: &Manifest, name: &str) -> Option<String> {
    m.rubrics
        .iter()
        .find(|rubric| rubric.name == name)
        .map(seikika_api::assess::rubric_hash)
}

/// A criterion is one answerable question: exactly one question mark, at the end, so an assessor
/// gives one verdict to one ask (docs/design/meta-standards.md B3).
fn one_question(question: &str) -> bool {
    let q = question.trim();
    q.ends_with('?') && q.matches('?').count() == 1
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
        .find(|(_, rel)| !rel.many)
        .map(|(name, rel)| (name, rel.to.clone()))?;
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
    for parent in d.entities.values().filter(|e| e.kind == parent_kind) {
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
    Some((parent_kind, (pairs > 0).then(|| agreeing * 100 / pairs)))
}

/// One line per rubric whose kind has a to-one parent, with how often siblings agree, for the
/// root brief: a rubric at or above the meta-scoring package's `rollUpAgreement` is a candidate to
/// judge at its parent instead (docs/design/root-findings.md §3.3). Reads the live graph, which
/// `describe portal` does not have.
pub(crate) fn roll_ups(
    root: &std::path::Path,
    m: &Manifest,
    d: &seikika_derive::Derived,
) -> Vec<String> {
    let docs: Vec<Value> = crate::assess::assessment_files(root, m)
        .into_iter()
        .filter_map(|(_, doc)| doc.ok())
        .filter(|doc| seikika_api::assess::problems(m, doc).is_empty())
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
    docs: &[Value],
    committed: usize,
    kind_fields: &[String],
    review_rubric_hash: Option<&str>,
) -> Value {
    let (deterministic, hints) = crate::determinism::candidates(&r.criteria, kind_fields);
    let used: Vec<&Value> = docs
        .iter()
        .filter(|d| d["rubric"] == r.name.as_str())
        .collect();
    let verdicts_for = |c: &str| -> Vec<&Value> {
        used.iter()
            .flat_map(|d| d["verdicts"].as_array().into_iter().flatten())
            .filter(|v| v["criterion"] == c)
            .collect()
    };
    let always_pass: Vec<&String> = if used.len() >= 3 {
        r.criteria
            .iter()
            .map(|c| &c.name)
            .filter(|c| verdicts_for(c).iter().all(|v| v["verdict"] == "pass"))
            .collect()
    } else {
        vec![]
    };
    // Discrimination is shown by the rubric's own fixtures, not by how real subjects happen to
    // score: a standard whose subjects all pass is a success, not a weaker rubric. An example
    // counts when its case describes a subject and its reason says why it lands on that side, so
    // a pair of tokens such as "good" and "bad" does not.
    let one_sided: Vec<_> = r
        .criteria
        .iter()
        .filter(|c| {
            !["pass", "fail"].iter().all(|outcome| {
                c.examples
                    .iter()
                    .any(|e| e.verdict == *outcome && illustrates(&e.case, e.reason.as_deref()))
            })
        })
        .map(|c| &c.name)
        .collect();
    json!({
        "portal": portal, "name": r.name, "kind": r.kind, "subject": r.subject(),
        "described": filled(&r.description),
        "criteria": r.criteria.iter().map(|c| &c.name).collect::<Vec<_>>(),
        "unguided": r.criteria.iter().filter(|c| !guides(&c.guidance)).map(|c| &c.name).collect::<Vec<_>>(),
        // Every committed assessment is a use and a future re-assessment; only those on the current
        // rubric say how its criteria behave (alwaysPass), so the two counts differ after an edit.
        "assessments": committed, "currentAssessments": used.len(), "alwaysPass": always_pass, "oneSided": one_sided, "hash": hash(r),
        "notOneQuestion": r.criteria.iter().filter(|c| !one_question(&c.question)).map(|c| &c.name).collect::<Vec<_>>(),
        // What re-assessing every subject it has judged costs, in verdicts: the measured scope
        // (its committed assessments) times its criteria (docs/design/meta-standards.md B7).
        "refreshVerdicts": committed * r.criteria.len(),
        "reviewRubricHash": review_rubric_hash,
        // Criteria a rule or tool could decide instead of an agent, and signals a judgement word
        // demoted to a hint (D01M8Y571ZWW2ETYM027VJ8N5AX).
        "deterministicCandidates": deterministic,
        "determinismHints": hints,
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

fn model_description(name: &str, description: &Option<String>) -> bool {
    description.as_deref().is_some_and(|text| {
        let text = text.trim().trim_end_matches(['.', ':', '!']).trim_end();
        !text.is_empty()
            && !text.eq_ignore_ascii_case(name)
            && !["todo", "tbd"]
                .iter()
                .any(|placeholder| text.eq_ignore_ascii_case(placeholder))
    })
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
        if !k.reserved {
            out.push((
                "kind".into(),
                format!("kind:{portal}/{}", k.name),
                kind_record(portal, k, ctx, tested_entities),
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
                field_record(portal, &k.name, name, f, ctx),
            ));
        }
    }
    out
}

/// `kind`, `field`, `rubric`, `track`, `campaign`, `action` and `connector` records for a loaded
/// portal.
pub fn records(local: &Local, tested_entities: &BTreeSet<String>) -> Vec<(String, String, Value)> {
    let m = &local.manifest;
    let portal = m.portal.name.as_str();
    let ctx = Ctx {
        m,
        readers: readers(m),
        pop: population(local),
    };
    let mut out = kind_records(portal, &ctx, tested_entities);
    let docs = assessments(local);
    let counts = committed(local);
    // Rubrics are judged by the rubric for rubrics, which judges itself too: its assessment is
    // keyed to its definition, so writing one never makes another one due.
    let review_hash = review_rubric_hash(m, "rubric-quality");
    for r in &m.rubrics {
        out.push((
            "rubric".into(),
            format!("rubric:{portal}/{}", r.name),
            rubric_record(
                portal,
                r,
                &docs,
                counts.get(&r.name).copied().unwrap_or(0),
                &m.kinds
                    .iter()
                    .find(|k| k.name == r.kind)
                    .map(|k| k.fields.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default(),
                review_hash.as_deref(),
            ),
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
            connector_record(portal, c, local),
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
    fn a_criterion_is_one_question() {
        assert!(super::one_question("Does the rule measure its intent?"));
        assert!(!super::one_question("Is it cited? Is it fair?"));
        assert!(!super::one_question(
            "Describe how well it measures its intent."
        ));
        assert!(super::one_question("  Is it cited?  "));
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
        let before = super::rubric_record("seikika", &rubric, &[], 0, &[], Some(&own));
        let after = super::rubric_record("seikika", &rubric, &[assessment], 1, &[], Some(&own));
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
