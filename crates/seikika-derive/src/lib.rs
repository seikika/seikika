//! The derived-state pipeline (docs/v1-spec.md §6) implements [`DerivedState`] with
//! [`FullRecompute`] and the opt-in [`incremental::Incremental`] (D37).
//! The executable reference is `examples/reference-portal/tools/reference.py`. The
//! outputs of [`Derived::reference_files`] must match its files byte for byte (P2).

mod cardinality;
pub mod compose;
pub mod incremental;
pub mod judged;
pub mod model_kinds;
pub mod plan;
pub mod pyjson;
mod relations;
mod source_hash;
pub mod testing;
mod traversal;

use rayon::prelude::*;
use seikika_expr::{Expr, ExprValue, NoAnswer, Scope, lazy_map, with_vals, with_vars};
use seikika_model::Manifest;
use seikika_model::manifest::{Kind, TupleDerivation, VerdictRule};
use seikika_store::InputSnapshot;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Derived state, recomputed from inputs (D37).
pub trait DerivedState: Send + Sync {
    fn recompute(&self, manifest: &Manifest, inputs: &InputSnapshot) -> Derived;
}

/// The v1 engine: everything, every time, in parallel where stages allow.
#[derive(Debug, Clone, Copy, Default)]
pub struct FullRecompute;

impl DerivedState for FullRecompute {
    fn recompute(&self, manifest: &Manifest, inputs: &InputSnapshot) -> Derived {
        self.recompute_at(manifest, inputs, &OnceLock::new())
    }
}

impl FullRecompute {
    /// Refresh report observers after independent inventory reconciliation.
    ///
    /// Observers are aggregate cards, excluded from their own inputs. Leave ordinary
    /// scores, entity fields and provenance untouched. Other callers see unavailable evidence by default.
    pub fn apply_execution_gaps(
        &self,
        manifest: &Manifest,
        derived: &mut Derived,
        gaps: &[String],
    ) {
        if !manifest.scorecards.iter().any(|c| c.reads_execution_gaps()) {
            return;
        }
        let pipeline = Pipeline::new(manifest);
        pipeline.score_aggregates(derived, Some(gaps));
        pipeline.score_comparisons(derived, true);
        pipeline.score_campaigns(derived, &OnceLock::new());
    }

    fn recompute_at(
        &self,
        manifest: &Manifest,
        inputs: &InputSnapshot,
        as_of: &OnceLock<String>,
    ) -> Derived {
        Pipeline::new(manifest).run(inputs, None, as_of)
    }
}

/// One derived entity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entity {
    pub kind: String,
    /// Merged, authority and computed fields (not `id`).
    pub fields: Map<String, Value>,
    /// Which source (or `authority:codeowners`, `computed`) produced each field.
    pub provenance: BTreeMap<String, String>,
    /// Inbound relation → source entity ids, sorted.
    #[serde(skip)]
    pub inbound: BTreeMap<String, Vec<String>>,
    /// The raw records that contributed fragments: (connector, record kind, external id), sorted.
    /// Used to route refresh commands to connectors (connector-control §6).
    #[serde(skip)]
    pub records: Vec<(String, String, String)>,
}

/// One scorecard result for one entity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Score {
    pub level: String,
    /// The kind or trait matched, but appliesTo could not decide eligibility. Rule results
    /// in that case are unknown independently of the subject's rule evidence.
    #[serde(
        default,
        rename = "scopeUnknown",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub scope_unknown: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<BTreeMap<String, String>>,
    /// For failing rules with an `evidence` expression: what makes them fail.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub evidence: BTreeMap<String, Value>,
    /// For failing rules with a `measure` expression: the number the ratchet compares.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub measures: BTreeMap<String, f64>,
    /// For rules with a `value` expression: the number a comparison compares, pass or fail.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, f64>,
    /// Rules, or `appliesTo`, that could not be worked out for another reason than missing data.
    /// [`Derived::diagnostics`] tells of them (`rule.error`).
    #[serde(skip)]
    pub failed: BTreeMap<String, String>,
}

/// A comparative scorecard's result: the subject against each peer, rule by rule.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comparison {
    pub subject: String,
    pub peers: Vec<String>,
    /// rule → peer → `ahead`, `parity`, `behind` or `unknown` (the subject's standing).
    pub rules: BTreeMap<String, BTreeMap<String, String>>,
    /// peer → the subject's standing over every rule, by `verdict_rule`.
    pub verdict: BTreeMap<String, String>,
    /// `anyBehind`: `behind` if any rule is, then `unknown`, then `ahead` if any rule is, else
    /// `parity`. `majority`: `unknown` if any rule is, else more rules ahead than behind is
    /// `ahead`, fewer is `behind`, as many is `parity` (D01M87WF2QZVPTD8CGDZKY133CD).
    #[serde(rename = "verdictRule")]
    pub verdict_rule: String,
}

/// Entities of one mapping rule that several records describe differently, where the last record
/// wins.
#[derive(Default)]
struct Overwritten {
    ids: BTreeSet<String>,
    example: Option<String>,
}

impl Overwritten {
    /// `values` of the record `later` go over `kept`, which `earlier` set for the entity `id`.
    fn note(
        &mut self,
        id: &str,
        earlier: &str,
        later: &str,
        kept: &Map<String, Value>,
        values: &Map<String, Value>,
    ) {
        let differ: Vec<&str> = values
            .iter()
            .filter(|(name, v)| !v.is_null() && kept.get(*name).is_some_and(|old| old != *v))
            .map(|(name, _)| name.as_str())
            .collect();
        if differ.is_empty() {
            return;
        }
        self.ids.insert(id.to_owned());
        self.example.get_or_insert_with(|| {
            let differ = differ.join(", ");
            format!("{id} comes from {earlier} and {later}, which differ in {differ}")
        });
    }

    fn message(&self) -> Option<String> {
        let example = self.example.as_ref()?;
        Some(format!(
            "{} id(s) come from several records with different values, and the last record wins \
             (e.g. {example}); check the id expression",
            self.ids.len()
        ))
    }
}

/// What a mapping rule sets for nothing, because the kind's `sources` do not list its connector.
fn unlisted(kind: &Kind, source: &str, values: &Map<String, Value>) -> Option<String> {
    let unread: Vec<&str> = values
        .keys()
        .filter(|name| {
            let spec = kind.fields.get(*name);
            spec.is_some_and(|spec| spec.computed.is_none() && spec.authority.is_none())
        })
        .filter(|name| {
            let order = kind.sources.fields.get(*name);
            !order
                .unwrap_or(&kind.sources.default)
                .iter()
                .any(|s| s == source)
        })
        .map(String::as_str)
        .collect();
    (!unread.is_empty()).then(|| {
        format!(
            "sets {}, but `sources` of kind {} does not list {source} for it; the value is dropped",
            unread.join(", "),
            kind.name
        )
    })
}

/// A problem found while deriving (never fatal: the pipeline always produces a result).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub location: String,
    pub message: String,
}

/// One entity's standing on a campaign.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CampaignEntity {
    pub meeting: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<String>,
}

/// A milestone with whether the campaign has reached it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignMilestoneResult {
    pub name: String,
    pub target_percent: u8,
    pub met: bool,
}

/// Progress of one campaign after scorecards are scored (D01M7Y11G0YZT23W26Z9D3XW68Y).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignProgress {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    pub target_percent: u8,
    pub in_scope: usize,
    pub meeting: usize,
    pub percent: u8,
    pub on_target: bool,
    /// Sum of the included rules' measures over in-scope entities (rules with a `measure`).
    /// Campaigns over counted standards pay this down; `seikika report` compares it with the
    /// value its baseline recorded when the campaign started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measure: Option<f64>,
    pub milestones: Vec<CampaignMilestoneResult>,
    pub entities: BTreeMap<String, CampaignEntity>,
}

/// Everything the pipeline produces for one snapshot.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Derived {
    /// `<input version>.<manifest hash prefix>` once a caller sets it; the pipeline leaves the
    /// input version only.
    pub snapshot: String,
    pub entities: BTreeMap<String, Entity>,
    /// scorecard → entity → score
    pub scores: BTreeMap<String, BTreeMap<String, Score>>,
    /// campaign → progress
    pub campaigns: BTreeMap<String, CampaignProgress>,
    /// comparative scorecard → comparison
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub comparisons: BTreeMap<String, Comparison>,
    /// Sorted, de-duplicated OpenFGA tuples (`{user, relation, object}`).
    pub tuples: Vec<Value>,
    /// action → input → entity → options
    pub options: BTreeMap<String, BTreeMap<String, BTreeMap<String, Vec<String>>>>,
    pub orphans: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Derived {
    /// The entity as CEL sees it: fields plus `id`.
    pub fn entity_json(&self, id: &str) -> Option<Value> {
        self.entities.get(id).map(|e| {
            let mut m = e.fields.clone();
            m.insert("id".into(), id.into());
            Value::Object(m)
        })
    }

    /// The reference model's five output files, as (relative path, contents).
    pub fn reference_files(&self) -> Vec<(&'static str, String)> {
        let entities: Vec<Value> = self
            .entities
            .iter()
            .map(|(id, e)| json!({"id": id, "kind": e.kind, "fields": e.fields, "provenance": e.provenance}))
            .collect();
        vec![
            (
                "expected/entities.json",
                pyjson::pretty(&Value::Array(entities)),
            ),
            (
                "expected/scorecards.json",
                pyjson::pretty(&serde_json::to_value(&self.scores).unwrap()),
            ),
            (
                "expected/options.json",
                pyjson::pretty(&serde_json::to_value(&self.options).unwrap()),
            ),
            (
                "expected/orphans.json",
                pyjson::pretty(&serde_json::to_value(&self.orphans).unwrap()),
            ),
            (
                "authz/tuples.expected.json",
                pyjson::pretty(&Value::Array(self.tuples.clone())),
            ),
        ]
    }
}

/// Bind catalog fields directly. Going through `entity_json` copies the entire
/// JSON tree before the CEL conversion, which already copies the values it needs.
fn entity_value(id: &str, entity: &Entity) -> ExprValue {
    let fields = entity
        .fields
        .iter()
        .map(|(name, value)| (name.clone(), ExprValue::from_json(value)));
    ExprValue::map(fields.chain(std::iter::once((
        "id".into(),
        ExprValue::from_json(&Value::String(id.into())),
    ))))
}

#[derive(Clone)]
struct EntityOut {
    id: String,
    scores: Vec<(String, Score)>,
    tuples: Vec<Value>,
    options: Vec<(String, String, Vec<String>)>,
    diagnostics: Vec<Diagnostic>,
}

type ComputedFields = Vec<(String, Result<Value, String>)>;

/// Compiled expressions for one manifest.
struct Pipeline<'m> {
    m: &'m Manifest,
    /// Each expression the manifest declares, compiled on first use: a rule whose source sent no
    /// records, like most of the reserved kinds' in a portal that doesn't feed them, costs nothing.
    exprs: HashMap<String, OnceLock<Result<Expr, String>>, source_hash::SourceHash>,
    policy: ExprValue,
    contracts: HashMap<&'m str, &'m seikika_model::manifest::EntityTrait>,
}

/// A mapped record: its entity id, field values, and relation edges as (slot, target).
type Mapped = (String, Map<String, Value>, Vec<(usize, String)>);

type BySource = BTreeMap<String, Map<String, Value>>;
type Fragments = BTreeMap<String, BySource>;

// A source can contain files from many repositories. Compare against existing
// fragments before they are overwritten. Only disagreements need extra storage.
#[derive(Default)]
struct Conflicts(BTreeMap<String, BTreeSet<String>>);

impl Conflicts {
    fn observe(
        &mut self,
        id: &str,
        field: &str,
        sources: &[String],
        prior: &BySource,
        value: Option<&Value>,
    ) {
        let Some(owner) = value.and_then(Value::as_str) else {
            return;
        };
        if sources
            .iter()
            .filter_map(|src| prior.get(src)?.get(field)?.as_str())
            .any(|previous| previous != owner)
        {
            self.0
                .entry(id.to_owned())
                .or_default()
                .insert(field.to_owned());
        }
    }

    fn frozen(&self, id: &str, field: &str) -> bool {
        self.0.get(id).is_some_and(|fields| fields.contains(field))
    }
}

impl<'m> Pipeline<'m> {
    fn new(m: &'m Manifest) -> Self {
        let mut sources: Vec<&str> = Vec::new();
        for k in &m.kinds {
            for r in &k.map {
                sources.push(&r.id);
                sources.push(&r.set);
                sources.extend(r.relations.values().map(String::as_str));
            }
            sources.extend(k.fields.values().filter_map(|f| f.computed.as_deref()));
        }
        for s in &m.scorecards {
            sources.extend(s.applies_to.as_deref());
            sources.extend(s.rules.iter().map(|r| r.check.as_str()));
            sources.extend(s.rules.iter().filter_map(|r| r.evidence.as_deref()));
            sources.extend(s.rules.iter().filter_map(|r| r.measure.as_deref()));
            sources.extend(s.rules.iter().filter_map(|r| r.value.as_deref()));
        }
        for t in m.authz.iter().flat_map(|a| &a.tuples) {
            if let TupleDerivation::Kind { emit, .. } = t {
                sources.push(emit);
            }
        }
        let enum_from: Vec<String> = m
            .actions
            .iter()
            .flat_map(|a| enum_from_inputs(&a.inputs))
            .map(|(_, e)| e)
            .collect();
        sources.extend(enum_from.iter().map(String::as_str));
        let exprs = sources
            .into_iter()
            .map(|s| (s.to_owned(), OnceLock::new()))
            .collect();
        let policy = ExprValue::from_json(&Value::Object(m.policies.clone()));
        let contracts = m.traits.iter().map(|t| (t.name.as_str(), t)).collect();
        Pipeline {
            m,
            exprs,
            policy,
            contracts,
        }
    }

    fn expr(&self, src: &str) -> Result<&Expr, String> {
        match self
            .exprs
            .get(src)
            .map(|c| c.get_or_init(|| Expr::compile(src)))
        {
            Some(Ok(e)) => Ok(e),
            Some(Err(e)) => Err(e.clone()),
            None => Err(format!("expression not compiled: {src}")),
        }
    }

    fn json_in(&self, src: &str, ctx: &Scope<'_>) -> Result<Value, String> {
        self.expr(src)?.json_in(ctx)
    }

    fn map_record(
        &self,
        r: &seikika_store::Record,
        rule: &seikika_model::manifest::MapRule,
        connector: Option<&ExprValue>,
        relation_maps: &[(&String, &String, Option<usize>)],
    ) -> Result<Mapped, String> {
        let record = ExprValue::from_json(&r.data);
        // The envelope's observation time, kept out of `record` (D01M8VRYSQN2FXT38V61ZXJZSGP).
        let observed_at =
            ExprValue::from_json(&r.observed_at.as_deref().map_or(Value::Null, Value::from));
        let mut vars = vec![
            ("record", &record),
            ("observedAt", &observed_at),
            ("policy", &self.policy),
        ];
        vars.extend(connector.map(|name| ("connector", name)));
        with_vars(&vars, |ctx| {
            let id = match self.json_in(&rule.id, ctx)? {
                Value::String(s) => s,
                other => {
                    return Err(format!(
                        "{}: id must be a string, got {other}",
                        r.external_id
                    ));
                }
            };
            let values = match self.json_in(&rule.set, ctx)? {
                // An extension's rule sets its own namespace's fields.
                Value::Object(m) => match &rule.namespace {
                    Some(ns) => m
                        .into_iter()
                        .map(|(k, v)| (format!("{ns}.{k}"), v))
                        .collect(),
                    None => m,
                },
                other => {
                    return Err(format!("{}: set must be a map, got {other}", r.external_id));
                }
            };
            let mut rels = Vec::new();
            for (rel, e, slot) in relation_maps {
                match self.json_in(e, ctx)? {
                    Value::Array(ts) => {
                        if let Some(slot) = slot {
                            rels.extend(ts.into_iter().filter_map(|t| match t {
                                Value::String(t) => Some((*slot, t)),
                                _ => None,
                            }));
                        }
                    }
                    other => {
                        return Err(format!("relation {rel} must be a list, got {other}"));
                    }
                }
            }
            Ok((id, values, rels))
        })
    }

    fn run(
        &self,
        inputs: &InputSnapshot,
        pass: Option<&incremental::Pass>,
        as_of: &OnceLock<String>,
    ) -> Derived {
        let timings = std::env::var_os("SEIKIKA_TIMINGS").is_some();
        // Read the clock only when asked: wasm32 (the federation playground) has none.
        let mut clock = timings.then(std::time::Instant::now);
        let mut lap = |label: &str| {
            if let Some(c) = clock.as_mut() {
                eprintln!("  {label:<22} {:>8.2?}", c.elapsed());
                *c = std::time::Instant::now();
            }
        };
        let mut d = Derived {
            snapshot: inputs.version.to_string(),
            ..Derived::default()
        };
        let kinds: BTreeMap<&str, &Kind> =
            self.m.kinds.iter().map(|k| (k.name.as_str(), k)).collect();
        let relation_plan = relations::Plan::new(&kinds);

        // 1. Map raw records to fragments per source, plus relation edges.
        let mut conflicts = Conflicts::default();
        let mut fragments: Fragments = BTreeMap::new();
        let mut kind_of: HashMap<String, &Kind> = HashMap::new();
        // An extension's rules decorate entities and never create them, even when they read an
        // identity source. For a kind with extensions, record which of its own rules' sources saw
        // each entity; a kind without extensions keeps the plain check, at no cost.
        let extended: std::collections::HashSet<&str> = self
            .m
            .kinds
            .iter()
            .filter(|k| k.map.iter().any(|r| r.namespace.is_some()))
            .map(|k| k.name.as_str())
            .collect();
        let mut identified: HashMap<String, Vec<String>> = HashMap::new();
        // Entity ids each extension rule decorated, to find rules that matched no entity.
        let mut decorated: Vec<(String, Vec<String>)> = Vec::new();
        let mut records_of: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
        let mut edges = Vec::new();
        for (ki, kind) in self.m.kinds.iter().enumerate() {
            let merged_kind = kinds[kind.name.as_str()];
            let slots = &relation_plan.by_kind[kind.name.as_str()];
            for (ri, rule) in kind.map.iter().enumerate() {
                // Where the rule was written: a wildcard rule's expansions share it.
                let at = self.m.map_rule_at(ki, ri).0;
                let (conn, rkind) = rule.from_parts();
                let source = rule.source_label();
                let claim_fields: Vec<_> = merged_kind
                    .fields
                    .values()
                    .filter_map(|field| {
                        let name = &field.authority.as_ref()?.claim;
                        let sources = merged_kind
                            .sources
                            .fields
                            .get(name)
                            .unwrap_or(&merged_kind.sources.default);
                        sources.contains(&source).then_some((name, sources))
                    })
                    .collect();
                // Each bound variable costs every record a little, and few rules name this one.
                let connector = [&rule.id, &rule.set]
                    .into_iter()
                    .chain(rule.relations.values())
                    .any(|e| e.contains("connector"))
                    .then(|| ExprValue::from_json(&Value::from(conn)));
                let relation_maps: Vec<_> = rule
                    .relations
                    .iter()
                    .map(|(name, expression)| (name, expression, slots.get(name.as_str()).copied()))
                    .collect();
                let recs: Vec<&seikika_store::Record> = inputs
                    .records
                    .iter()
                    .filter(|r| r.connector == conn && r.kind == rkind)
                    .collect();
                let mapped: Vec<Result<Mapped, String>> = recs
                    .par_iter()
                    .map(|r| {
                        let evaluate =
                            || self.map_record(r, rule, connector.as_ref(), &relation_maps);
                        match pass {
                            Some(pass) => pass.mapping(ki, ri, r, evaluate),
                            None => evaluate(),
                        }
                    })
                    .collect();
                let mut sampled = false;
                let mut overwritten = Overwritten::default();
                let mut ids_decorated: Vec<String> = Vec::new();
                for (rec, item) in recs.iter().zip(mapped) {
                    match item {
                        Ok((id, values, rels)) => {
                            // One record per rule: a `set` key the kind doesn't declare is
                            // dropped at the merge, so a typo would otherwise vanish quietly.
                            if !sampled {
                                sampled = true;
                                let unknown: Vec<&str> = values
                                    .keys()
                                    .map(String::as_str)
                                    .filter(|k| !kind.fields.contains_key(*k))
                                    .collect();
                                if !unknown.is_empty() {
                                    d.diagnostics.push(Diagnostic {
                                        code: "map.unknown-field",
                                        location: format!("kinds[{}].map[{at}]", kind.name),
                                        message: format!(
                                            "sets {}, which kind {} doesn't declare; the value is dropped",
                                            unknown.join(", "),
                                            kind.name
                                        ),
                                    });
                                }
                                if let Some(message) = unlisted(kind, &source, &values) {
                                    d.diagnostics.push(Diagnostic {
                                        code: "map.unlisted-source",
                                        location: format!("kinds[{}].map[{at}]", kind.name),
                                        message,
                                    });
                                }
                            }
                            if rule.namespace.is_some() {
                                ids_decorated.push(id.clone());
                            }
                            kind_of.insert(id.clone(), merged_kind);
                            if rule.namespace.is_none() && extended.contains(kind.name.as_str()) {
                                let sources = identified.entry(id.clone()).or_default();
                                if !sources.contains(&source) {
                                    sources.push(source.clone());
                                }
                            }
                            let records = records_of.entry(id.clone()).or_default();
                            let twin = records
                                .iter()
                                .find(|(c, k, x)| {
                                    *c == rec.connector && *k == rec.kind && *x != rec.external_id
                                })
                                .map(|(_, _, x)| x.clone());
                            records.push((
                                rec.connector.clone(),
                                rec.kind.clone(),
                                rec.external_id.clone(),
                            ));
                            let prior = fragments.entry(id.clone()).or_default();
                            for (name, sources) in &claim_fields {
                                conflicts.observe(&id, name, sources, prior, values.get(*name));
                            }
                            let frag = prior.entry(source.clone()).or_default();
                            if let Some(twin) = twin {
                                overwritten.note(&id, &twin, &rec.external_id, frag, &values);
                            }
                            frag.extend(values.into_iter().filter(|(_, v)| !v.is_null()));
                            if !rels.is_empty() {
                                edges.push(relations::Observation {
                                    kind: kind.name.as_str(),
                                    source: id,
                                    record: rec,
                                    targets: rels,
                                });
                            }
                        }
                        Err(e) => d.diagnostics.push(Diagnostic {
                            code: "map.error",
                            location: format!("kinds[{}].map[{at}]", kind.name),
                            message: e,
                        }),
                    }
                }
                if let Some(message) = overwritten.message() {
                    d.diagnostics.push(Diagnostic {
                        code: "map.same-id",
                        location: format!("kinds[{}].map[{at}]", kind.name),
                        message,
                    });
                }
                if !ids_decorated.is_empty() {
                    decorated.push((format!("kinds[{}].map[{at}]", kind.name), ids_decorated));
                }
            }
        }

        lap("map");
        // 2. Native values are one more source.
        for n in &inputs.native {
            fragments
                .entry(n.entity.clone())
                .or_default()
                .entry("native".into())
                .or_default()
                .insert(n.field.clone(), n.value.clone());
        }

        // 3–4. Existence (identity sources only) and merge by per-field precedence. Entities merge
        //      independently, in parallel, moving each chosen value out of its fragment.
        type Merged<'k> = Option<(&'k Kind, Map<String, Value>, BTreeMap<String, String>)>;
        let merged: Vec<(String, Merged)> = fragments
            .into_par_iter()
            .map(|(id, mut by_source)| {
                let Some(&kind) = kind_of.get(&id) else {
                    return (id, None);
                };
                let checked = extended.contains(kind.name.as_str());
                let established = |s: &String| {
                    if !checked || s == "native" {
                        by_source.contains_key(s)
                    } else {
                        identified
                            .get(&id)
                            .is_some_and(|sources| sources.contains(s))
                    }
                };
                if !kind.identity_from.iter().any(established) {
                    return (id, None);
                }
                let mut fields = Map::new();
                let mut provenance = BTreeMap::new();
                // Each extension namespace is an object, empty without data, so CEL can ask
                // `has(entity.ci.coverage)` of any entity of the kind.
                for ns in kind.fields.values().filter_map(|f| f.namespace.as_ref()) {
                    fields
                        .entry(ns.clone())
                        .or_insert_with(|| Value::Object(Map::new()));
                }
                for (name, spec) in &kind.fields {
                    if spec.computed.is_some() || spec.authority.is_some() {
                        continue;
                    }
                    if conflicts.frozen(&id, name) {
                        continue;
                    }
                    let order = kind
                        .sources
                        .fields
                        .get(name)
                        .unwrap_or(&kind.sources.default);
                    if let Some((src, v)) = order.iter().find_map(|s| {
                        by_source
                            .get_mut(s)
                            .and_then(|f| f.remove(name))
                            .map(|v| (s, v))
                    }) {
                        seikika_model::extend::put(&mut fields, name, v);
                        provenance.insert(name.clone(), src.clone());
                    }
                }
                (id, Some((kind, fields, provenance)))
            })
            .collect();
        for (id, m) in merged {
            let Some((kind, fields, provenance)) = m else {
                d.orphans.push(id);
                continue;
            };
            let mut records = records_of.remove(&id).unwrap_or_default();
            records.sort();
            d.entities.insert(
                id,
                Entity {
                    kind: kind.name.clone(),
                    fields,
                    provenance,
                    inbound: BTreeMap::new(),
                    records,
                },
            );
        }

        // An extension rule whose every id matched no entity usually has a typo in its id.
        for (location, ids) in decorated {
            if !ids.iter().any(|id| d.entities.contains_key(id)) {
                d.diagnostics.push(Diagnostic {
                    code: "map.no-match",
                    location,
                    message: format!(
                        "none of its {} record(s) matched an entity of the kind (e.g. {}); check \
                         the id expression",
                        ids.len(),
                        ids[0]
                    ),
                });
            }
        }
        lap("native+merge");
        // 5. CODEOWNERS authority (D17).
        self.authority(&mut d, &kinds, &conflicts);

        lap("authority");
        // 6. Relations: inbound lists of source ids (sorted), empty when declared but absent.
        //    Entity ids are numbered in sorted order, so sorting numbers sorts ids.
        let index: HashMap<&str, u32> = d
            .entities
            .keys()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i as u32))
            .collect();
        let ids: Vec<String> = d.entities.keys().cloned().collect();
        // Inbound lists by entity number, keyed by relation names borrowed from the manifest.
        let mut inbound: Vec<BTreeMap<&str, Vec<u32>>> = vec![BTreeMap::new(); ids.len()];
        for k in &self.m.kinds {
            for (rel, spec) in &k.relations {
                for (i, e) in d.entities.values().enumerate() {
                    if spec.to.contains(&e.kind) {
                        inbound[i].entry(rel.as_str()).or_default();
                    }
                }
            }
        }
        let claims = relations::resolve(
            &relation_plan,
            &edges,
            &d.entities,
            &index,
            &mut inbound,
            &mut d.diagnostics,
        );
        claims.diagnose(self.m, &d.entities, &mut d.diagnostics);
        drop(edges);
        inbound.par_iter_mut().for_each(|rels| {
            for v in rels.values_mut() {
                v.sort_unstable();
                v.dedup();
            }
        });
        drop(index);
        lap("relations");

        // 7. Computed fields: CEL over the entity (without computed fields), inbound (lazy lists)
        //    and policy.
        self.compute_fields(&mut d, &kinds, &ids, &inbound, pass);
        // Back to ids, in parallel; `inbound` is in entity order, as `d.entities` iterates.
        let named: Vec<BTreeMap<String, Vec<String>>> = inbound
            .into_par_iter()
            .map(|rels| {
                rels.into_iter()
                    .map(|(rel, srcs)| {
                        let srcs = srcs.into_iter().map(|s| ids[s as usize].clone());
                        (rel.to_owned(), srcs.collect())
                    })
                    .collect()
            })
            .collect();
        for (e, rels) in d.entities.values_mut().zip(named) {
            e.inbound = rels;
        }
        lap("computed");

        // 8–10. One pass per entity: bind it once, then evaluate its scorecards, tuple derivations
        //       and action input options.
        struct PerKind<'a> {
            scorecards: Vec<&'a seikika_model::manifest::Scorecard>,
            emits: Vec<&'a str>,
            options: Vec<(&'a str, String, String)>, // (action, input, CEL)
        }
        // Index declared selectors once: a portal with one card per kind stays linear
        // as its catalog grows, and a shared card is assigned only to explicit implementers.
        let mut cards_by_target: HashMap<&str, Vec<_>> = HashMap::new();
        // A scorecard that reads `cards` runs after every other score exists.
        for card in self.m.scorecards.iter().filter(|card| !reads_cards(card)) {
            cards_by_target
                .entry(card.target_label())
                .or_default()
                .push(card);
        }
        let mut per_kind: HashMap<&str, PerKind> = HashMap::new();
        for k in &self.m.kinds {
            per_kind.insert(
                &k.name,
                PerKind {
                    scorecards: std::iter::once(&k.name)
                        .chain(&k.implements)
                        .filter_map(|name| cards_by_target.get(name.as_str()))
                        .flatten()
                        .copied()
                        .collect(),
                    emits: vec![],
                    options: vec![],
                },
            );
        }
        let mut static_tuples: Vec<Value> = Vec::new();
        for t in self.m.authz.iter().flat_map(|a| &a.tuples) {
            match t {
                TupleDerivation::Static { tuples: ts } => static_tuples.extend(ts.iter().cloned()),
                TupleDerivation::Kind { kind, emit } => {
                    if let Some(p) = per_kind.get_mut(kind.as_str()) {
                        p.emits.push(emit);
                    }
                }
            }
        }
        for a in &self.m.actions {
            if let Some(p) = per_kind.get_mut(a.kind.as_str()) {
                p.options.extend(
                    enum_from_inputs(&a.inputs)
                        .into_iter()
                        .map(|(input, e)| (a.name.as_str(), input, e)),
                );
            }
        }

        let outs: Vec<EntityOut> = ids
            .par_iter()
            .filter_map(|id| {
                let entity = &d.entities[id];
                let p = &per_kind[entity.kind.as_str()];
                if p.scorecards.is_empty() && p.emits.is_empty() && p.options.is_empty() {
                    return None;
                }
                let evaluate = || {
                    let value = entity_value(id, entity);
                    with_vars(&[("entity", &value), ("policy", &self.policy)], |ctx| {
                        let mut out = EntityOut {
                            id: id.clone(),
                            scores: vec![],
                            tuples: vec![],
                            options: vec![],
                            diagnostics: vec![],
                        };
                        for sc in &p.scorecards {
                            out.scores
                                .push((sc.name.clone(), self.score_entity(sc, id, entity, ctx)));
                        }
                        for emit in &p.emits {
                            match self.json_in(emit, ctx) {
                                Ok(Value::Array(xs)) => out.tuples.extend(xs),
                                Ok(other) => out.diagnostics.push(Diagnostic {
                                    code: "tuples.error",
                                    location: id.clone(),
                                    message: format!("emit must return a list, got {other}"),
                                }),
                                Err(m) => out.diagnostics.push(Diagnostic {
                                    code: "tuples.error",
                                    location: id.clone(),
                                    message: m,
                                }),
                            }
                        }
                        for (action, input, src) in &p.options {
                            match self.json_in(src, ctx) {
                                Ok(Value::Array(xs)) => {
                                    let mut opts: Vec<String> = xs
                                        .iter()
                                        .filter_map(|x| x.as_str().map(str::to_owned))
                                        .collect();
                                    opts.sort();
                                    out.options.push((action.to_string(), input.clone(), opts));
                                }
                                Ok(other) => out.diagnostics.push(Diagnostic {
                                    code: "options.error",
                                    location: format!("{action}:{id}"),
                                    message: format!("enumFrom must return a list, got {other}"),
                                }),
                                Err(m) => out.diagnostics.push(Diagnostic {
                                    code: "options.error",
                                    location: format!("{action}:{id}"),
                                    message: m,
                                }),
                            }
                        }
                        out
                    })
                };
                Some(match pass {
                    Some(pass) => pass.outputs(id, entity, evaluate),
                    None => evaluate(),
                })
            })
            .collect();
        let mut tuples: BTreeMap<String, Value> = static_tuples
            .into_iter()
            .map(|t| (pyjson::compact(&t), t))
            .collect();
        for o in outs {
            for (card, score) in o.scores {
                d.scores
                    .entry(card)
                    .or_default()
                    .insert(o.id.clone(), score);
            }
            for t in o.tuples {
                tuples.insert(pyjson::compact(&t), t);
            }
            for (action, input, opts) in o.options {
                d.options
                    .entry(action)
                    .or_default()
                    .entry(input)
                    .or_default()
                    .insert(o.id.clone(), opts);
            }
            d.diagnostics.extend(o.diagnostics);
        }
        self.score_aggregates(&mut d, None);
        failed_rules(&mut d);
        self.score_comparisons(&mut d, false);
        self.score_campaigns(&mut d, as_of);
        d.tuples = tuples.into_values().collect();
        lap("scores+tuples+options");
        d.orphans.sort();
        d
    }

    fn compute_fields(
        &self,
        d: &mut Derived,
        kinds: &BTreeMap<&str, &Kind>,
        ids: &[String],
        inbound: &[BTreeMap<&str, Vec<u32>>],
        pass: Option<&incremental::Pass>,
    ) {
        let base: Vec<ExprValue> = ids
            .par_iter()
            .map(|id| entity_value(id, &d.entities[id]))
            .collect();
        let changed = pass.map(|pass| pass.changed_bases(&d.entities));
        let graph = traversal::Graph::new(self.m, inbound);
        let computed: Vec<(&str, ComputedFields)> = ids
            .par_iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let kind = kinds[d.entities[id].kind.as_str()];
                let fields: Vec<_> = kind
                    .fields
                    .iter()
                    .filter_map(|(n, f)| f.computed.as_ref().map(|c| (n, c)))
                    .collect();
                if fields.is_empty() {
                    return None;
                }
                let routes = graph.routes(i as u32, kind, pass);
                let evaluate = || {
                    let lists = inbound[i].iter().map(|(rel, srcs)| {
                        (
                            (*rel).to_owned(),
                            std::sync::Arc::new(
                                srcs.iter()
                                    .map(|&s| base[s as usize].clone())
                                    .collect::<Vec<_>>(),
                            ),
                        )
                    });
                    with_vals(
                        &[("entity", &base[i]), ("policy", &self.policy)],
                        vec![("inbound", lazy_map(lists))],
                        |ctx| {
                            fields
                                .into_iter()
                                .map(|(n, c)| {
                                    let result = match routes.get(n.as_str()) {
                                        None => self.json_in(c, ctx),
                                        Some(Err(message)) => Err(message.to_string()),
                                        Some(Ok(paths)) => {
                                            let value = traversal::values(paths, &base);
                                            ctx.with_vars(&[("paths", &value)], |scope| {
                                                self.json_in(c, scope)
                                            })
                                        }
                                    };
                                    (n.clone(), result)
                                })
                                .collect::<Vec<_>>()
                        },
                    )
                };
                let values = match pass.zip(changed.as_ref()) {
                    Some((pass, changed)) => {
                        pass.computed(id, &inbound[i], ids, changed, &routes, evaluate)
                    }
                    None => evaluate(),
                };
                Some((id.as_str(), values))
            })
            .collect();
        drop(base);
        Self::write_computed(d, computed);
    }

    fn write_computed(d: &mut Derived, computed: Vec<(&str, ComputedFields)>) {
        for (id, fields) in computed {
            for (field, r) in fields {
                match r {
                    Ok(v) => {
                        let e = d.entities.get_mut(id).unwrap();
                        seikika_model::extend::put(&mut e.fields, &field, v);
                        e.provenance.insert(field, "computed".into());
                    }
                    Err(msg) => d.diagnostics.push(Diagnostic {
                        code: "computed.error",
                        location: format!("{id}.{field}"),
                        message: msg,
                    }),
                }
            }
        }
    }

    /// Comparative scorecards: the subject against each peer (D01M857ZB468ZM2YS6GNSEG6YB9).
    fn score_comparisons(&self, d: &mut Derived, refresh: bool) {
        for sc in &self.m.scorecards {
            let Some(c) = &sc.compare else { continue };
            let scores = d.scores.get(&sc.name);
            for id in std::iter::once(&c.subject).chain(&c.peers) {
                if !refresh && !d.entities.contains_key(id) {
                    d.diagnostics.push(Diagnostic {
                        code: "compare.missing",
                        location: format!("scorecard {}", sc.name),
                        message: format!("compares {id}, which is not in the catalog"),
                    });
                }
            }
            let score = |id: &str| {
                scores
                    .and_then(|s| s.get(id))
                    .filter(|s| s.level != "skipped")
            };
            let subject = score(&c.subject);
            let mut rules: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
            let mut verdict = BTreeMap::new();
            for peer in &c.peers {
                let other = score(peer);
                let standings: Vec<&str> = sc
                    .rules
                    .iter()
                    .map(|r| {
                        let v = rule_standing(r, subject, other);
                        rules
                            .entry(r.name.clone())
                            .or_default()
                            .insert(peer.clone(), v.into());
                        v
                    })
                    .collect();
                let count = |v: &str| standings.iter().filter(|s| **s == v).count();
                let overall = match c.verdict {
                    VerdictRule::AnyBehind => ["behind", "unknown", "ahead"]
                        .into_iter()
                        .find(|v| standings.contains(v))
                        .unwrap_or("parity"),
                    VerdictRule::Majority if count("unknown") > 0 => "unknown",
                    VerdictRule::Majority => match count("ahead").cmp(&count("behind")) {
                        std::cmp::Ordering::Greater => "ahead",
                        std::cmp::Ordering::Less => "behind",
                        std::cmp::Ordering::Equal => "parity",
                    },
                };
                verdict.insert(peer.clone(), overall.to_owned());
            }
            d.comparisons.insert(
                sc.name.clone(),
                Comparison {
                    subject: c.subject.clone(),
                    peers: c.peers.clone(),
                    rules,
                    verdict,
                    verdict_rule: c.verdict.as_str().to_owned(),
                },
            );
        }
    }

    /// Campaign progress from scorecard outcomes (intersection scope, AND includes).
    fn score_campaigns(&self, d: &mut Derived, as_of: &OnceLock<String>) {
        if self.m.campaigns.is_empty() {
            return;
        }
        let as_of = as_of.get_or_init(utc_ymd_today);
        let cards: BTreeMap<&str, &seikika_model::manifest::Scorecard> = self
            .m
            .scorecards
            .iter()
            .map(|s| (s.name.as_str(), s))
            .collect();
        for c in &self.m.campaigns {
            d.campaigns.insert(
                c.name.clone(),
                score_one_campaign(c, &d.scores, &cards, as_of),
            );
        }
    }

    /// A trait scorecard sees its declared fields and the stable entity ID. The projection
    /// also covers dynamic indexing and evidence expressions that return the entire entity.
    fn score_entity(
        &self,
        card: &seikika_model::manifest::Scorecard,
        id: &str,
        entity: &Entity,
        ctx: &Scope<'_>,
    ) -> Score {
        let Some(contract) = card
            .target_trait
            .as_deref()
            .and_then(|name| self.contracts.get(name))
        else {
            return self.score(card, id, ctx);
        };
        let observations = contract.fields.keys().filter_map(|field| {
            entity
                .fields
                .get(field)
                .map(|value| (field.clone(), ExprValue::from_json(value)))
        });
        let subject = ExprValue::map(observations.chain(std::iter::once((
            "id".into(),
            ExprValue::from_json(&Value::String(id.into())),
        ))));
        ctx.with_vars(&[("entity", &subject)], |scope| self.score(card, id, scope))
    }

    /// One scorecard for the entity bound in `ctx`.
    fn score(
        &self,
        sc: &seikika_model::manifest::Scorecard,
        entity: &str,
        ctx: &Scope<'_>,
    ) -> Score {
        let mut failed = BTreeMap::new();
        let applies = sc.applies_to.as_deref().map_or(Ok(true), |a| {
            self.decide(a, ctx)
                .map_err(|e| note(&mut failed, "appliesTo", e))
        });
        if let Ok(false) = applies {
            return Score {
                scope_unknown: false,
                level: "skipped".into(),
                rules: None,
                evidence: BTreeMap::new(),
                measures: BTreeMap::new(),
                values: BTreeMap::new(),
                failed,
            };
        }
        let mut outcomes = BTreeMap::new();
        let mut evidence = BTreeMap::new();
        let mut measures = BTreeMap::new();
        let mut values = BTreeMap::new();
        for r in &sc.rules {
            let answer = applies.and_then(|_| {
                self.decide(&r.check, ctx)
                    .map_err(|e| note(&mut failed, &r.name, e))
            });
            let mut outcome = match answer {
                Ok(true) => "pass",
                Ok(false) => "fail",
                Err(()) => "unknown",
            };
            if outcome == "fail"
                && self.m.waivers.iter().any(|w| {
                    w.lapsed.is_none()
                        && w.scorecard == sc.name
                        && w.entity == entity
                        && w.rule == r.name
                })
            {
                outcome = "waived";
            }
            if let Some(v) = self.evidence(r, outcome, ctx) {
                evidence.insert(r.name.clone(), v);
            }
            if let Some(n) = self.measure(r, outcome, ctx) {
                measures.insert(r.name.clone(), n);
            }
            if let Some(n) = r
                .value
                .as_deref()
                .filter(|_| applies.is_ok())
                .and_then(|e| self.json_in(e, ctx).ok()?.as_f64())
            {
                values.insert(r.name.clone(), n);
            }
            outcomes.insert(r.name.clone(), outcome.to_string());
        }
        let level = level_ignoring_unknown(sc, &outcomes).unwrap_or_else(|| "none".into());
        Score {
            scope_unknown: applies.is_err(),
            level,
            rules: Some(outcomes),
            evidence,
            measures,
            values,
            failed,
        }
    }

    /// What a check or an `appliesTo` decides. `null` is how one says that it cannot tell.
    fn decide(&self, src: &str, ctx: &Scope<'_>) -> Result<bool, NoAnswer> {
        let expr = self.expr(src).map_err(NoAnswer::Failed)?;
        let answer = expr.answer_in(ctx)?;
        answer.as_bool().ok_or_else(|| {
            if answer.is_null() {
                NoAnswer::Missing
            } else {
                NoAnswer::Failed("it does not answer true or false".into())
            }
        })
    }

    /// What makes a failing (or waived) rule fail, or why an unknown one has no data. Evidence is
    /// best-effort: an error is shown as such, never fails the rule twice.
    fn evidence(
        &self,
        r: &seikika_model::manifest::Rule,
        outcome: &str,
        ctx: &Scope<'_>,
    ) -> Option<Value> {
        match (outcome, &r.evidence, &r.data_from) {
            ("fail" | "waived", Some(e), _) => Some(
                self.json_in(e, ctx)
                    .unwrap_or_else(|m| serde_json::json!({"error": m})),
            ),
            ("unknown", _, Some(src)) => {
                Some(serde_json::json!([format!("no data from connector {src}")]))
            }
            _ => None,
        }
    }

    /// A failing rule's `measure`. Best-effort like evidence: a non-number is left out, and the
    /// ratchet falls back to the evidence count.
    fn measure(
        &self,
        r: &seikika_model::manifest::Rule,
        outcome: &str,
        ctx: &Scope<'_>,
    ) -> Option<f64> {
        let e = r.measure.as_deref().filter(|_| outcome == "fail")?;
        self.json_in(e, ctx).ok()?.as_f64()
    }

    /// Scorecards whose checks read `cards` (other scorecards' levels). They run after the first
    /// pass, so a repository level can be the lowest constituent without a cycle.
    fn score_aggregates(&self, d: &mut Derived, gaps: Option<&[String]>) {
        let deferred: Vec<&seikika_model::manifest::Scorecard> = self
            .m
            .scorecards
            .iter()
            .filter(|sc| {
                if gaps.is_some() {
                    sc.reads_execution_gaps()
                } else {
                    reads_cards(sc)
                }
            })
            .collect();
        if deferred.is_empty() {
            return;
        }
        let gaps = ExprValue::from_json(&gaps.map_or_else(
            || serde_json::json!(["Execution coverage unavailable. Run the local report."]),
            |g| serde_json::json!(g),
        ));
        let constituents: BTreeSet<&str> = self
            .m
            .scorecards
            .iter()
            .filter(|sc| !reads_cards(sc))
            .map(|sc| sc.name.as_str())
            .collect();
        let summaries = constituent_summaries(self.m, &d.scores);
        let by_kind: BTreeMap<_, Vec<_>> = self
            .m
            .kinds
            .iter()
            .map(|kind| {
                let selected = deferred
                    .iter()
                    .copied()
                    .filter(|sc| sc.targets_kind(kind))
                    .collect();
                (kind.name.as_str(), selected)
            })
            .collect();
        let ids: Vec<String> = d
            .entities
            .iter()
            .filter(|(_, e)| {
                by_kind
                    .get(e.kind.as_str())
                    .is_some_and(|cards| !cards.is_empty())
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let entity = &d.entities[&id];
            let value = entity_value(&id, entity);
            let cards = watched_constituents(entity, &summaries, &constituents);
            let scores: Vec<(String, Score)> = with_vars(
                &[
                    ("entity", &value),
                    ("policy", &self.policy),
                    ("cards", &cards),
                    ("executionGaps", &gaps),
                ],
                |ctx| {
                    by_kind[entity.kind.as_str()]
                        .iter()
                        .map(|sc| (sc.name.clone(), self.score_entity(sc, &id, entity, ctx)))
                        .collect()
                },
            );
            for (name, score) in scores {
                d.scores.entry(name).or_default().insert(id.clone(), score);
            }
        }
    }

    fn authority(&self, d: &mut Derived, kinds: &BTreeMap<&str, &Kind>, conflicts: &Conflicts) {
        let mut updates: Vec<(String, String, Value)> = Vec::new();
        // CODEOWNERS teams (`@acme/payments`) by the reserved Group whose externalIds name them on
        // a forge (`github:acme/payments`, `gitlab:acme/payments`).
        let team_to_group: HashMap<String, &str> = d
            .entities
            .iter()
            .filter(|(_, g)| g.kind == "Group")
            .flat_map(|(gid, g)| {
                g.fields
                    .get("externalIds")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter_map(|x| x.strip_prefix("github:").or(x.strip_prefix("gitlab:")))
                    .map(move |t| (format!("@{t}"), gid.as_str()))
            })
            .collect();
        for (id, e) in &d.entities {
            for (fname, spec) in &kinds[e.kind.as_str()].fields {
                let Some(a) = &spec.authority else { continue };
                if conflicts.frozen(id, &a.claim) {
                    // Never infer an owner from CODEOWNERS while claims disagree.
                    updates.push((id.clone(), fname.clone(), json!({"status":"unverified"})));
                    continue;
                }
                let claim = e.fields.get(&a.claim).and_then(Value::as_str);
                let owning: Vec<&str> = codeowners_for(e.fields.get(&a.rules), &a.path)
                    .iter()
                    .filter_map(|t| team_to_group.get(t.as_str()).copied())
                    .collect();
                let value = match claim {
                    Some(c) if owning.contains(&c) => {
                        json!({"status": "verified", "owner": c, "claim": c})
                    }
                    Some(c) => json!({"status": "unverified", "claim": c}),
                    None if owning.len() == 1 => json!({"status": "inferred", "owner": owning[0]}),
                    None => json!({"status": "none"}),
                };
                updates.push((id.clone(), fname.clone(), value));
            }
        }
        for (id, field, value) in updates {
            let e = d.entities.get_mut(&id).unwrap();
            e.fields.insert(field.clone(), value);
            e.provenance.insert(field, "authority:codeowners".into());
        }
    }
}

/// Gaps for one entity against the includes that score it; `None` if the entity is out of scope:
/// skipped by an include, or scored by none. An include on another kind's scorecard doesn't apply
/// to the entity, so a campaign over rules and scorecards scopes each by its own card.
fn campaign_entity(
    id: &str,
    includes: &[seikika_model::manifest::CampaignInclude],
    scores: &BTreeMap<String, BTreeMap<String, Score>>,
    cards: &BTreeMap<&str, &seikika_model::manifest::Scorecard>,
) -> Option<CampaignEntity> {
    let mut gaps = Vec::new();
    let mut applies = false;
    for inc in includes {
        let Some(score) = scores.get(&inc.scorecard).and_then(|m| m.get(id)) else {
            continue;
        };
        if score.level == "skipped" {
            return None;
        }
        applies = true;
        if let Some(at) = &inc.at_least {
            let Some(sc) = cards.get(inc.scorecard.as_str()) else {
                gaps.push(format!("{}: unknown scorecard", inc.scorecard));
                continue;
            };
            if level_rank(sc, &score.level) < level_rank(sc, at) {
                gaps.push(format!("{}:atLeast {at} ({})", inc.scorecard, score.level));
            }
        }
        for rule in &inc.rules {
            let outcome = score
                .rules
                .as_ref()
                .and_then(|m| m.get(rule))
                .map(String::as_str)
                .unwrap_or("unknown");
            if outcome != "pass" {
                gaps.push(format!("{}:rule {rule} ({outcome})", inc.scorecard));
            }
        }
    }
    applies.then_some(CampaignEntity {
        meeting: gaps.is_empty(),
        gaps,
    })
}

/// Whether an entity with these results met `c`, or `None` when `c` does not apply to it. `results`
/// holds scorecard → its level and rule outcomes, such as those of an earlier day.
pub fn meets_campaign(
    m: &Manifest,
    c: &seikika_model::manifest::Campaign,
    results: &BTreeMap<&str, (&str, &BTreeMap<String, String>)>,
) -> Option<bool> {
    let id = "subject";
    let scores = results
        .iter()
        .map(|(card, (level, rules))| {
            let score = Score {
                level: (*level).to_owned(),
                scope_unknown: false,
                failed: Default::default(),
                rules: Some((*rules).clone()),
                evidence: BTreeMap::new(),
                measures: BTreeMap::new(),
                values: BTreeMap::new(),
            };
            ((*card).to_owned(), BTreeMap::from([(id.to_owned(), score)]))
        })
        .collect();
    let cards = m.scorecards.iter().map(|s| (s.name.as_str(), s)).collect();
    campaign_entity(id, &c.includes, &scores, &cards).map(|e| e.meeting)
}

fn score_one_campaign(
    c: &seikika_model::manifest::Campaign,
    scores: &BTreeMap<String, BTreeMap<String, Score>>,
    cards: &BTreeMap<&str, &seikika_model::manifest::Scorecard>,
    as_of: &str,
) -> CampaignProgress {
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    for inc in &c.includes {
        if let Some(rows) = scores.get(&inc.scorecard) {
            candidates.extend(rows.keys().cloned());
        }
    }
    let mut entities = BTreeMap::new();
    let mut in_scope = 0usize;
    let mut meeting = 0usize;
    let mut measure: Option<f64> = None;
    for id in candidates {
        let Some(ent) = campaign_entity(&id, &c.includes, scores, cards) else {
            continue;
        };
        for inc in &c.includes {
            let Some(s) = scores.get(&inc.scorecard).and_then(|m| m.get(&id)) else {
                continue;
            };
            for (rule, n) in &s.measures {
                if inc.rules.is_empty() || inc.rules.contains(rule) {
                    *measure.get_or_insert(0.0) += n;
                }
            }
        }
        in_scope += 1;
        if ent.meeting {
            meeting += 1;
        }
        entities.insert(id, ent);
    }
    let target = c.target_percent();
    // Rounded to the nearest percent for display, but never 100 while an entity falls short;
    // targets compare exact counts.
    let percent = (meeting * 100 + in_scope / 2)
        .checked_div(in_scope)
        .unwrap_or(0)
        // 6,331 of 6,359 rounds to 100; show 99 until every entity meets the goal.
        .min(if meeting < in_scope { 99 } else { 100 }) as u8;
    let reached = |goal: u8| in_scope > 0 && meeting * 100 >= usize::from(goal) * in_scope;
    CampaignProgress {
        status: campaign_status(c, as_of),
        track: c.track.clone(),
        target_percent: target,
        in_scope,
        meeting,
        percent,
        on_target: reached(target),
        measure: measure.or_else(|| campaign_measured(c, cards).then_some(0.0)),
        milestones: c
            .milestones
            .iter()
            .map(|m| CampaignMilestoneResult {
                name: m.name.clone(),
                target_percent: m.target_percent,
                met: reached(m.target_percent),
            })
            .collect(),
        entities,
    }
}

/// Whether any rule the campaign includes declares a `measure` (so a sum of zero means done).
fn campaign_measured(
    c: &seikika_model::manifest::Campaign,
    cards: &BTreeMap<&str, &seikika_model::manifest::Scorecard>,
) -> bool {
    c.includes.iter().any(|inc| {
        cards.get(inc.scorecard.as_str()).is_some_and(|sc| {
            sc.rules.iter().any(|r| {
                r.measure.is_some() && (inc.rules.is_empty() || inc.rules.contains(&r.name))
            })
        })
    })
}

/// Campaign lifecycle from draft / override / dates vs `as_of` (`YYYY-MM-DD`).
pub fn campaign_status(c: &seikika_model::manifest::Campaign, as_of: &str) -> String {
    if c.draft {
        return "draft".into();
    }
    if let Some(s) = &c.status {
        return s.clone();
    }
    if c.start.as_deref().is_some_and(|s| s > as_of) {
        return "scheduled".into();
    }
    if c.end.as_deref().is_some_and(|e| e < as_of) {
        return "ended".into();
    }
    "active".into()
}

/// Today's UTC date as `YYYY-MM-DD` (Howard Hinnant civil_from_days).
pub fn utc_ymd_today() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Whether scoring depends on other scorecards and runs in the aggregate pass.
pub fn reads_cards(sc: &seikika_model::manifest::Scorecard) -> bool {
    fn token(s: &str) -> bool {
        s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|t| t == "cards")
    }
    sc.reads_execution_gaps()
        || sc.applies_to.as_deref().is_some_and(token)
        || sc.rules.iter().any(|r| {
            token(&r.check)
                || r.evidence.as_deref().is_some_and(token)
                || r.measure.as_deref().is_some_and(token)
                || r.value.as_deref().is_some_and(token)
        })
}

/// One entry per scorecard that has at least one counted entity: the lowest level, with unknown
/// rules dropped out of that level. Fixture samples under `/demo/` are not counted, so a ladder
/// of bad fixtures does not set the repository level.
fn constituent_summaries(
    m: &Manifest,
    scores: &BTreeMap<String, BTreeMap<String, Score>>,
) -> Vec<Value> {
    let mut out = Vec::new();
    for sc in &m.scorecards {
        if reads_cards(sc) {
            continue;
        }
        let Some(rows) = scores.get(&sc.name) else {
            continue;
        };
        let Some((level, rank)) = constituent_level(sc, rows) else {
            continue;
        };
        out.push(json!({"name": sc.name, "level": level, "rank": rank}));
    }
    out
}

/// Bind the watched constituent summaries. An undeclared name still gets an entry so a rule
/// can distinguish it from a declared constituent with no counted rows.
fn watched_constituents(
    entity: &Entity,
    summaries: &[Value],
    constituents: &BTreeSet<&str>,
) -> ExprValue {
    let watch: Vec<&str> = entity
        .fields
        .get("watch")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let selected = summaries
        .iter()
        .filter(|summary| {
            summary["name"]
                .as_str()
                .is_some_and(|name| watch.contains(&name))
        })
        .cloned()
        .chain(
            watch
                .iter()
                .copied()
                .filter(|name| !constituents.contains(name))
                .map(
                    |name| json!({"name": name, "level": "not a declared constituent", "rank": 0}),
                ),
        )
        .collect();
    ExprValue::from_json(&Value::Array(selected))
}

fn constituent_level(
    sc: &seikika_model::manifest::Scorecard,
    rows: &BTreeMap<String, Score>,
) -> Option<(String, i64)> {
    let mut best: Option<(usize, String)> = None;
    for (id, score) in rows {
        if id.contains("/demo/") || score.level == "skipped" {
            continue;
        }
        let Some(rules) = &score.rules else {
            continue;
        };
        let Some(level) = level_ignoring_unknown(sc, rules) else {
            continue;
        };
        let rank = level_rank(sc, &level);
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, level));
        }
    }
    best.map(|(rank, level)| (level, rank as i64))
}

fn counts_as_pass(outcome: &str) -> bool {
    outcome == "pass" || outcome == "waived"
}

/// The subject's standing against one peer on one rule. Values decide when both sides have one
/// (within `tolerance` is parity); otherwise outcomes do (pass over waived over fail). An entity
/// with no score, or an `unknown` outcome, makes the standing `unknown`.
fn rule_standing(
    r: &seikika_model::manifest::Rule,
    subject: Option<&Score>,
    peer: Option<&Score>,
) -> &'static str {
    let (Some(s), Some(p)) = (subject, peer) else {
        return "unknown";
    };
    let order = |o: std::cmp::Ordering| match o {
        std::cmp::Ordering::Greater => "ahead",
        std::cmp::Ordering::Equal => "parity",
        std::cmp::Ordering::Less => "behind",
    };
    if let (Some(a), Some(b)) = (s.values.get(&r.name), p.values.get(&r.name)) {
        let tol = r.tolerance.unwrap_or(0.0) * a.abs().max(b.abs());
        if (a - b).abs() <= tol {
            return "parity";
        }
        let o = a.total_cmp(b);
        return order(if r.better.as_deref() == Some("lower") {
            o.reverse()
        } else {
            o
        });
    }
    let rank = |sc: &Score| match sc.rules.as_ref()?.get(&r.name)?.as_str() {
        "pass" => Some(2),
        "waived" => Some(1),
        "fail" => Some(0),
        _ => None,
    };
    match (rank(s), rank(p)) {
        (Some(a), Some(b)) => order(a.cmp(&b)),
        _ => "unknown",
    }
}

/// Highest level whose known rules pass or are waived. An all-unknown level stops the climb,
/// so a card with no data at that level is not granted it. `None` when every rule is unknown
/// (the entity is dropped from the repository rollup; the displayed level is `none`).
fn level_ignoring_unknown(
    sc: &seikika_model::manifest::Scorecard,
    outcomes: &BTreeMap<String, String>,
) -> Option<String> {
    if outcomes.values().all(|o| o == "unknown") {
        return None;
    }
    let mut level = "none".to_string();
    for lvl in &sc.levels {
        let at: Vec<_> = sc.rules.iter().filter(|r| &r.level == lvl).collect();
        if at.is_empty() {
            continue;
        }
        if at
            .iter()
            .all(|r| outcomes.get(&r.name).is_some_and(|o| o == "unknown"))
        {
            break;
        }
        let ok = at
            .iter()
            .filter(|r| outcomes.get(&r.name).is_some_and(|o| o != "unknown"))
            .all(|r| outcomes.get(&r.name).is_some_and(|o| counts_as_pass(o)));
        if ok {
            level = lvl.clone();
        } else {
            break;
        }
    }
    Some(level)
}

fn level_rank(sc: &seikika_model::manifest::Scorecard, level: &str) -> usize {
    if level == "none" {
        0
    } else {
        sc.levels
            .iter()
            .position(|l| l == level)
            .map_or(0, |i| i + 1)
    }
}

fn note(failed: &mut BTreeMap<String, String>, rule: &str, why: NoAnswer) {
    if let NoAnswer::Failed(why) = why {
        failed.insert(rule.to_owned(), why);
    }
}

/// A rule that is unknown because its expression failed looks like one whose data is missing, and
/// neither holds a level back. So each such rule is told once, with an entity to try it on.
fn failed_rules(d: &mut Derived) {
    for (card, scores) in &d.scores {
        let mut rules: BTreeMap<&str, (usize, &str, &str)> = BTreeMap::new();
        for (id, score) in scores {
            for (rule, why) in &score.failed {
                rules.entry(rule).or_insert((0, id, why)).0 += 1;
            }
        }
        for (rule, (count, id, why)) in rules {
            let others = match count - 1 {
                0 => String::new(),
                1 => " and 1 other".into(),
                n => format!(" and {n} others"),
            };
            d.diagnostics.push(Diagnostic {
                code: "rule.error",
                location: format!("{card}.{rule}"),
                message: format!("unknown for {id}{others}: {why}"),
            });
        }
    }
}

/// Owners of `path`: the last matching CODEOWNERS rule wins (`*`, `/exact`, or a glob).
pub fn codeowners_for(rules: Option<&Value>, path: &str) -> Vec<String> {
    let mut owners = Vec::new();
    for rule in rules.and_then(Value::as_array).into_iter().flatten() {
        let pat = rule
            .get("pattern")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if pat == "*" || pat.strip_prefix('/') == Some(path) || glob(pat, path) {
            owners = rule
                .get("owners")
                .and_then(Value::as_array)
                .map(|o| {
                    o.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
        }
    }
    owners
}

/// fnmatch-style matching with `*` and `?`.
fn glob(pat: &str, s: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pat.chars().collect(), s.chars().collect());
    let (mut pi, mut ti, mut star, mut mark) = (0, 0, None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(sp) = star {
            pi = sp + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// Top-level action input properties with `enumFrom`, as (input name, CEL).
pub fn enum_from_inputs(inputs: &Value) -> Vec<(String, String)> {
    inputs
        .get("properties")
        .and_then(Value::as_object)
        .map(|props| {
            props
                .iter()
                .filter_map(|(n, p)| {
                    p.get("enumFrom")
                        .and_then(Value::as_str)
                        .map(|e| (n.clone(), e.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_and_codeowners() {
        assert!(glob("*.yaml", "catalog-info.yaml"));
        assert!(!glob("docs/*", "catalog-info.yaml"));
        let rules = json!([{"pattern": "*", "owners": ["@a"]}, {"pattern": "/catalog-info.yaml", "owners": ["@b"]}]);
        assert_eq!(
            codeowners_for(Some(&rules), "catalog-info.yaml"),
            vec!["@b".to_string()]
        );
    }

    #[test]
    fn a_campaign_over_two_kinds_scopes_each_entity_by_its_own_card() {
        let score = |level: &str| Score {
            scope_unknown: false,
            failed: Default::default(),
            level: level.into(),
            rules: None,
            evidence: BTreeMap::new(),
            measures: BTreeMap::new(),
            values: BTreeMap::new(),
        };
        let card = |name: &str| -> seikika_model::manifest::Scorecard {
            serde_json::from_value(
                json!({"name": name, "kind": "K", "owner": "group:x", "levels": ["bronze"], "rules": []}),
            )
            .expect("a scorecard")
        };
        let (r, s) = (card("review-rule"), card("review-scorecard"));
        let cards: BTreeMap<&str, _> = [("review-rule", &r), ("review-scorecard", &s)].into();
        let mut scores = BTreeMap::new();
        scores.insert(
            "review-rule".to_string(),
            BTreeMap::from([
                ("rule:a".to_string(), score("none")),
                ("rule:b".to_string(), score("bronze")),
                ("rule:c".to_string(), score("skipped")),
            ]),
        );
        scores.insert(
            "review-scorecard".to_string(),
            BTreeMap::from([("scorecard:x".to_string(), score("none"))]),
        );
        let includes: Vec<seikika_model::manifest::CampaignInclude> =
            serde_json::from_value(json!([
                {"scorecard": "review-rule", "atLeast": "bronze"},
                {"scorecard": "review-scorecard", "atLeast": "bronze"}
            ]))
            .expect("includes");
        let of = |id: &str| campaign_entity(id, &includes, &scores, &cards).map(|e| e.meeting);
        assert_eq!(of("rule:a"), Some(false));
        assert_eq!(of("rule:b"), Some(true));
        assert_eq!(of("scorecard:x"), Some(false));
        assert_eq!(of("rule:c"), None, "skipped is out of scope");
        assert_eq!(of("crate:z"), None, "no include scores it");
    }

    #[test]
    fn results_of_an_earlier_day_are_judged_as_todays_are() {
        let card = |name: &str| {
            json!({"name": name, "kind": "K", "owner": "group:x", "levels": ["bronze", "silver"],
                "rules": [{"name": "runbook", "level": "bronze", "check": "true"}]})
        };
        let m: Manifest = serde_json::from_value(json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "p", "owner": "group:x", "seikika": "0.1"},
            "scorecards": [card("ready"), card("safe")],
            "campaigns": [{"name": "both", "owner": "group:x", "includes": [
                {"scorecard": "ready", "atLeast": "bronze"},
                {"scorecard": "safe", "rules": ["runbook"]}]}]
        }))
        .expect("a manifest");
        let rules = |outcome: &str| BTreeMap::from([("runbook".to_owned(), outcome.to_owned())]);
        let (pass, fail) = (rules("pass"), rules("fail"));
        let meets = |ready: &str, safe| {
            let results = [("ready", (ready, &pass)), ("safe", ("none", safe))];
            meets_campaign(&m, &m.campaigns[0], &results.into())
        };
        assert_eq!(meets("silver", &pass), Some(true));
        assert_eq!(meets("none", &pass), Some(false));
        assert_eq!(meets("silver", &fail), Some(false));
        assert_eq!(
            meets_campaign(&m, &m.campaigns[0], &BTreeMap::new()),
            None,
            "nothing scored it then"
        );
    }
}
