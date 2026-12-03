//! Organization scenarios (docs/design/enterprise-federation.md §5): build every portal an
//! organization runs from its scenario, validate and derive each with the real pipeline, compose
//! each parent's federated view, and evaluate the scenario's assertions.
//!
//! Nothing here reads files, the clock or the network, so the same code runs in `cargo test`, in
//! `seikika-org-wasm` for the browser playground, and in the export that writes a scenario out as
//! real portal directories for the full CLI.

pub mod corpus;
pub mod evolve;
pub mod export;
pub mod issues;
pub mod peers;
pub mod scenario;
pub mod squads;

use scenario::{Package, PortalSpec, Scenario};
use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_expr::{Expr, ExprValue};
use seikika_model::Manifest;
use seikika_model::vocabulary::{Finding, Participant, Severity, TermDecl, Vocabulary, compose};
use seikika_store::{InputSnapshot, Record};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The version the generated `portal.seikika` field names.
pub const SEIKIKA: &str = "0.5";

/// One built portal: its manifest document and, when valid, its typed manifest and derived state.
pub struct Built {
    /// The portal key.
    pub key: String,
    /// The manifest document built from the scenario.
    pub document: Value,
    /// The typed manifest, when the portal is valid.
    pub manifest: Option<Manifest>,
    /// Entities and scores, when the portal is valid.
    pub derived: Option<Derived>,
    /// Load and validation diagnostics as `{code, path, message}`.
    pub diagnostics: Vec<Value>,
    /// The records the portal read.
    pub inputs: InputSnapshot,
    /// What each included package contributed.
    pub contributions: Vec<Contribution>,
}

/// The names one included package brings into a portal.
pub struct Contribution {
    /// The package key.
    pub package: String,
    /// Kinds it declares.
    pub kinds: Vec<String>,
    /// Extension namespaces it declares.
    pub extensions: Vec<String>,
    /// Scorecards it declares.
    pub scorecards: Vec<String>,
}

/// Run a scenario from its YAML text.
pub fn evaluate_text(text: &str) -> Value {
    match Scenario::parse(text) {
        Ok(s) => evaluate(&s),
        Err(e) => {
            let message = format!("scenario: {e}");
            json!({"ok": false, "scenarioErrors": [message],
                   "issues": [{"severity": "error", "code": "scenario.parse", "message": message}]})
        }
    }
}

/// Run a simulation request (JSON), for the evolution simulator: `{"kind": "change", "scenario":
/// <yaml>, "change": <evolve::Change>, "planned": bool}` plans and steps through a change;
/// `{"kind": "peers", "scenario": <yaml>, "without": [..], "events": [..], "rounds": n}` runs
/// gossip between peers. The answer is `{"error": ...}` when the request can't run.
pub fn simulate_text(text: &str) -> Value {
    let run = || -> Result<Value, String> {
        let req: Value = serde_json::from_str(text).map_err(|e| format!("request: {e}"))?;
        let s = Scenario::parse(req["scenario"].as_str().ok_or("request: no scenario")?)
            .map_err(|e| format!("scenario: {e}"))?;
        match req["kind"].as_str() {
            Some("change") => {
                let change: evolve::Change = serde_json::from_value(req["change"].clone())
                    .map_err(|e| format!("change: {e}"))?;
                let plan = evolve::plan(&s, &change, req["planned"] == true)?;
                let trace = evolve::simulate(&s, &plan)?;
                Ok(json!({"plan": plan, "trace": trace}))
            }
            Some("peers") => {
                let without: Vec<String> =
                    serde_json::from_value(req["without"].clone()).unwrap_or_default();
                let events: Vec<peers::Scheduled> = serde_json::from_value(req["events"].clone())
                    .map_err(|e| format!("events: {e}"))?;
                let rounds = req["rounds"].as_u64().unwrap_or(12).min(200);
                peers::simulate(&s, &without, &events, rounds)
            }
            _ => Err("request: kind is change or peers".into()),
        }
    };
    run().unwrap_or_else(|e| json!({"error": e}))
}

/// Portal keys in tree order: roots by key, each followed by its children by key, depth first.
pub fn tree_order(s: &Scenario) -> Vec<String> {
    fn visit(s: &Scenario, key: &str, out: &mut Vec<String>) {
        if out.iter().any(|k| k == key) {
            return; // a cycle; reported by check_structure
        }
        out.push(key.to_owned());
        for (child, _) in s
            .portals
            .iter()
            .filter(|(_, p)| p.parent.as_deref() == Some(key))
        {
            visit(s, child, out);
        }
    }
    let mut out = Vec::new();
    for (key, _) in s.portals.iter().filter(|(_, p)| p.parent.is_none()) {
        visit(s, key, &mut out);
    }
    out
}

/// The path of `key` below `ancestor`: `""` for itself, `a/b` for a grandchild.
pub fn source_path(s: &Scenario, ancestor: &str, key: &str) -> Option<String> {
    let mut path = Vec::new();
    let mut at = key;
    while at != ancestor {
        path.push(at);
        at = s.portals.get(at)?.parent.as_deref()?;
    }
    path.reverse();
    Some(path.join("/"))
}

/// Give every kind, extension and scorecard without an owner the owning team.
pub fn own(fragment: &Value, owner: &str) -> Value {
    let mut f = fragment.clone();
    for list in ["kinds", "kindExtensions", "scorecards"] {
        if let Some(items) = f.get_mut(list).and_then(Value::as_array_mut) {
            for item in items.iter_mut().filter_map(Value::as_object_mut) {
                item.entry("owner")
                    .or_insert_with(|| Value::from(Scenario::group(owner)));
            }
        }
    }
    f
}

fn names(fragment: &Value, list: &str, key: &str) -> Vec<String> {
    fragment
        .get(list)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| i.get(key).and_then(Value::as_str).map(str::to_owned))
        .collect()
}

fn package_label(key: &str, p: &Package) -> String {
    format!("{}@{}", p.name.as_deref().unwrap_or(key), p.version)
}

/// The external id a world record gets: its `id`, `slug`, `path` or `name`, else its position.
pub fn external_id(data: &Value, index: usize) -> String {
    ["id", "slug", "path", "name"]
        .iter()
        .find_map(|k| match data.get(*k) {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_else(|| index.to_string())
}

/// The manifest document a portal spec produces, before validation.
pub fn document(s: &Scenario, key: &str, spec: &PortalSpec) -> (Value, Vec<String>) {
    let mut errors = Vec::new();
    let mut doc = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {
            "name": key,
            "title": spec.title.clone().unwrap_or_else(|| key.to_owned()),
            "owner": Scenario::group(&spec.owner),
            "seikika": SEIKIKA,
        }
    });
    for i in &spec.include {
        let Some(p) = s.packages.get(i) else { continue };
        if let Err(e) = seikika_model::load::merge_document(
            &mut doc,
            own(&p.manifest, &p.owner),
            key,
            &package_label(i, p),
        ) {
            errors.push(e.to_string());
        }
    }
    if spec.manifest.is_object()
        && let Err(e) = seikika_model::load::merge_document(
            &mut doc,
            own(&spec.manifest, &spec.owner),
            key,
            &format!("{key} (own)"),
        )
    {
        errors.push(e.to_string());
    }
    let mut federation = Map::new();
    // Children are component portals in the directory named by their key (the export's layout).
    let components: Map<String, Value> = s
        .portals
        .iter()
        .filter(|(_, p)| p.parent.as_deref() == Some(key))
        .map(|(child, _)| (child.clone(), json!({"directory": child})))
        .collect();
    if !components.is_empty() {
        federation.insert("components".into(), components.into());
    }
    if !spec.terms.is_empty() {
        federation.insert(
            "terms".into(),
            serde_json::to_value(&spec.terms).unwrap_or_default(),
        );
    }
    if spec.strict_terms {
        federation.insert("strictTerms".into(), true.into());
    }
    if !spec.aliases.is_empty() {
        let aliases: Vec<Value> = spec
            .aliases
            .iter()
            .map(|a| {
                json!({"source": a.source.split('/').collect::<Vec<_>>(), "kind": a.kind,
                       "from": a.from, "to": a.to})
            })
            .collect();
        federation.insert("catalogAliases".into(), aliases.into());
    }
    if !federation.is_empty() {
        doc["federation"] = Value::Object(federation);
    }
    (doc, errors)
}

/// `<connector>/<record kind>` for every record a manifest document's connectors declare.
pub fn declared_records(doc: &Value) -> BTreeSet<String> {
    doc.get("connectors")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|c| {
            let name = c
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            c.get("records")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |r| format!("{name}/{r}"))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The records a portal reads: world records of the connectors it declares, plus its own.
pub fn inputs(s: &Scenario, spec: &PortalSpec, doc: &Value) -> InputSnapshot {
    let declared = declared_records(doc);
    let scopes: BTreeMap<&str, Result<Expr, String>> = spec
        .scope
        .iter()
        .map(|(c, e)| (c.as_str(), Expr::compile(e)))
        .collect();
    let in_scope = |connector: &str, data: &Value| match scopes.get(connector) {
        None => true,
        Some(Ok(e)) => e
            .eval(&[("record", &ExprValue::from_json(data))])
            .is_ok_and(|v| v.as_bool() == Some(true)),
        Some(Err(_)) => false,
    };
    let mut records = Vec::new();
    let world = s.world.iter().map(|w| (w, true));
    for ((from, list), shared) in world.chain(spec.fixtures.iter().map(|f| (f, false))) {
        if !declared.contains(from) {
            continue;
        }
        let (connector, kind) = from.split_once('/').unwrap_or((from, ""));
        for (i, data) in list.iter().enumerate() {
            if shared && !in_scope(connector, data) {
                continue;
            }
            records.push(Record {
                connector: connector.into(),
                kind: kind.into(),
                // Shaped like a connector's: `<connector>:<record kind>/<id>`.
                external_id: format!("{connector}:{kind}/{}", external_id(data, i)),
                data: data.clone(),
                observed_at: None,
            });
        }
    }
    records.sort_by(|a, b| {
        (&a.connector, &a.kind, &a.external_id).cmp(&(&b.connector, &b.kind, &b.external_id))
    });
    // A portal's own fixture overrides a world record with the same key.
    records.dedup_by(|later, earlier| {
        let same = later.connector == earlier.connector
            && later.kind == earlier.kind
            && later.external_id == earlier.external_id;
        if same {
            earlier.data = later.data.clone();
        }
        same
    });
    InputSnapshot {
        version: 1,
        records,
        native: vec![],
    }
}

/// Build, validate and derive one portal.
pub fn build(s: &Scenario, key: &str) -> Built {
    let spec = &s.portals[key];
    let (document, load_errors) = document(s, key, spec);
    let mut diagnostics: Vec<Value> = load_errors
        .into_iter()
        .map(|m| json!({"code": "include.conflict", "path": "", "message": m}))
        .collect();
    let contributions = spec
        .include
        .iter()
        .filter_map(|i| s.packages.get(i).map(|p| (i, p)))
        .map(|(i, p)| Contribution {
            package: i.clone(),
            kinds: names(&p.manifest, "kinds", "name"),
            extensions: names(&p.manifest, "kindExtensions", "namespace"),
            scorecards: names(&p.manifest, "scorecards", "name"),
        })
        .collect();
    let declared = declared_records(&document);
    let connectors: BTreeSet<&str> = declared
        .iter()
        .filter_map(|r| r.split_once('/'))
        .map(|(c, _)| c)
        .collect();
    for (connector, e) in &spec.scope {
        if !connectors.contains(connector.as_str()) {
            diagnostics.push(json!({"code": "scenario.scope-connector", "path": format!("/scope/{connector}"),
                "message": format!("scope names connector {connector}, which this portal doesn't declare, so it filters nothing")}));
        }
        match Expr::compile(e) {
            Err(message) => diagnostics.push(json!({"code": "scenario.scope", "path": format!("/scope/{connector}"), "message": message})),
            Ok(expr) => {
                // A scope that fails on a record drops it silently, so an expression that errors
                // (a misspelt field) would empty the portal without a word.
                let failure = s
                    .world
                    .iter()
                    .filter(|(k, _)| k.split_once('/').is_some_and(|(c, _)| c == connector))
                    .flat_map(|(_, list)| list)
                    .find_map(|r| expr.eval(&[("record", &ExprValue::from_json(r))]).err());
                if let Some(message) = failure {
                    diagnostics.push(json!({"code": "scenario.scope-error", "path": format!("/scope/{connector}"),
                        "message": format!("scope fails on a record, which drops it: {message}")}));
                }
            }
        }
    }
    for key in spec.fixtures.keys().filter(|k| !declared.contains(*k)) {
        diagnostics.push(json!({"code": "scenario.fixture", "path": format!("/fixtures/{key}"),
            "message": format!("fixture records for {key}, which none of this portal's connectors declare, are never read")}));
    }
    let inputs = inputs(s, spec, &document);
    let (manifest, errors) = if diagnostics.is_empty() {
        seikika_model::validate_manifest(&document, key)
    } else {
        (None, vec![])
    };
    diagnostics.extend(
        errors
            .iter()
            .map(|d| json!({"code": d.code, "path": d.path, "message": d.message})),
    );
    let derived = match &manifest {
        Some(m) if diagnostics.is_empty() => Some(FullRecompute.recompute(m, &inputs)),
        _ => None,
    };
    Built {
        key: key.to_owned(),
        document,
        manifest: if diagnostics.is_empty() {
            manifest
        } else {
            None
        },
        derived,
        diagnostics,
        inputs,
        contributions,
    }
}

fn kinds_json(m: &Manifest) -> Value {
    m.kinds
        .iter()
        .map(|k| {
            let fields: Map<String, Value> = k
                .fields
                .iter()
                .map(|(n, f)| {
                    let mut o = json!({"type": f.ty});
                    if let Some(ns) = &f.namespace {
                        o["namespace"] = ns.clone().into();
                    }
                    if let Some(owner) = &f.owner {
                        o["owner"] = owner.clone().into();
                    }
                    if f.computed.is_some() {
                        o["computed"] = true.into();
                    }
                    (n.clone(), o)
                })
                .collect();
            json!({"name": k.name, "owner": k.owner, "fields": fields,
                   "extensible": k.extensible.unwrap_or(true)})
        })
        .collect()
}

fn portal_json(s: &Scenario, b: &Built) -> Value {
    let spec = &s.portals[&b.key];
    let children: Vec<&String> = s
        .portals
        .iter()
        .filter(|(_, p)| p.parent.as_deref() == Some(&b.key))
        .map(|(k, _)| k)
        .collect();
    let includes: Vec<Value> = spec
        .include
        .iter()
        .filter_map(|i| s.packages.get(i).map(|p| (i, p)))
        .map(|(i, p)| {
            json!({"key": i, "name": p.name.clone().unwrap_or_else(|| i.clone()),
                   "version": p.version, "owner": Scenario::group(&p.owner)})
        })
        .collect();
    let mut out = json!({
        "key": b.key, "title": spec.title.clone().unwrap_or_else(|| b.key.clone()),
        "owner": Scenario::group(&spec.owner), "team": spec.owner,
        "parent": spec.parent, "children": children, "includes": includes,
        "valid": b.manifest.is_some(), "diagnostics": b.diagnostics,
        "records": b.inputs.records.len(),
    });
    if let (Some(m), Some(d)) = (&b.manifest, &b.derived) {
        definitions_json(&mut out, b, m);
        derived_json(&mut out, d);
    }
    out
}

/// A valid portal's kinds, extensions and scorecards, each with the package it came from.
fn definitions_json(out: &mut Value, b: &Built, m: &Manifest) {
    let package_of = |list: usize, name: &str| -> Value {
        b.contributions
            .iter()
            .find(|c| {
                [&c.kinds, &c.extensions, &c.scorecards][list]
                    .iter()
                    .any(|n| n == name)
            })
            .map_or(Value::Null, |c| c.package.clone().into())
    };
    out["kinds"] = kinds_json(m);
    if let Some(display) = &m.display {
        out["display"] = json!(display);
    }
    out["extensions"] = m
        .kind_extensions
        .iter()
        .map(|e| {
            let mut x = json!({"kind": e.kind, "namespace": e.namespace, "owner": e.owner,
                   "fields": e.fields.keys().collect::<Vec<_>>(),
                   "package": package_of(1, &e.namespace)});
            if let Some(display) = &e.display {
                x["display"] = json!(display);
            }
            x
        })
        .collect();
    out["scorecards"] = m
        .scorecards
        .iter()
        .map(|c| {
            let rules: Vec<Value> = c
                .rules
                .iter()
                .map(|r| json!({"name": r.name, "level": r.level, "fix": r.fix}))
                .collect();
            json!({"name": c.name, "kind": c.kind, "owner": c.owner, "levels": c.levels,
                   "title": c.title, "rules": rules, "package": package_of(2, &c.name)})
        })
        .collect();
}

/// A valid portal's entities, levels, rule results and derive diagnostics.
fn derived_json(out: &mut Value, d: &Derived) {
    out["entities"] = d
        .entities
        .iter()
        .map(|(id, e)| (id.clone(), json!({"kind": e.kind, "fields": e.fields})))
        .collect::<Map<_, _>>()
        .into();
    let per_card = |f: &dyn Fn(&seikika_derive::Score) -> Option<Value>| -> Value {
        d.scores
            .iter()
            .map(|(card, by)| {
                let m: Map<String, Value> = by
                    .iter()
                    .filter_map(|(id, sc)| f(sc).map(|v| (id.clone(), v)))
                    .collect();
                (card.clone(), Value::Object(m))
            })
            .collect::<Map<_, _>>()
            .into()
    };
    out["scores"] = per_card(&|sc| Some(sc.level.clone().into()));
    out["rules"] = per_card(&|sc| sc.rules.as_ref().map(|r| json!(r)));
    out["deriveDiagnostics"] = d
        .diagnostics
        .iter()
        .map(|x| json!({"code": x.code, "location": x.location, "message": x.message}))
        .collect();
}

/// Deep-merge entity fields: the first value of a base field wins (a later different value is a
/// conflict); namespace objects merge field by field.
fn merge_fields(
    into: &mut Map<String, Value>,
    from: &Map<String, Value>,
    namespaces: &BTreeSet<String>,
    source: &str,
    provenance: &mut Map<String, Value>,
    conflicts: &mut Vec<Value>,
) {
    for (k, v) in from {
        if namespaces.contains(k) {
            into.entry(k.clone())
                .or_insert_with(|| Value::Object(Map::new()));
        }
        if namespaces.contains(k)
            && let (Some(Value::Object(have)), Value::Object(add)) = (into.get_mut(k), v)
        {
            for (f, fv) in add {
                let name = format!("{k}.{f}");
                if let Some(existing) = have.get(f) {
                    if existing != fv {
                        conflicts.push(json!({"field": name, "kept": provenance.get(&name), "dropped": source}));
                    }
                    continue;
                }
                have.insert(f.clone(), fv.clone());
                provenance.insert(name, source.into());
            }
            continue;
        }
        match into.get(k) {
            Some(existing) if existing != v => {
                conflicts.push(json!({"field": k, "kept": provenance.get(k), "dropped": source}));
            }
            Some(_) => {}
            None => {
                into.insert(k.clone(), v.clone());
                provenance.insert(k.clone(), source.into());
            }
        }
    }
}

fn label(source: &str) -> &str {
    if source.is_empty() { "self" } else { source }
}

/// What a parent composes from: its members by source path, their vocabulary and its aliases.
struct Composer<'a> {
    members: Vec<(String, &'a Built)>,
    vocabulary: Vocabulary,
    aliases: BTreeMap<(String, String, String), String>,
}

impl<'a> Composer<'a> {
    fn new(s: &Scenario, key: &str, built: &'a BTreeMap<String, Built>) -> Self {
        let spec = &s.portals[key];
        let members: Vec<(String, &Built)> = tree_order(s)
            .iter()
            .filter_map(|k| source_path(s, key, k).map(|p| (p, &built[k])))
            .collect();
        let participants: Vec<Participant> = members
            .iter()
            .filter_map(|(p, b)| {
                b.manifest.as_ref().map(|m| Participant {
                    source: p.clone(),
                    manifest: m,
                })
            })
            .collect();
        let below: Vec<(String, &BTreeMap<String, TermDecl>)> = members
            .iter()
            .filter(|(p, _)| !p.is_empty())
            .filter_map(|(p, b)| s.portals.get(&b.key).map(|spec| (p.clone(), &spec.terms)))
            .collect();
        let vocabulary = compose(
            &participants,
            &spec.terms,
            &below,
            spec.strict_terms,
            spec.parent.is_some(),
        );
        let aliases = spec
            .aliases
            .iter()
            .map(|a| {
                (
                    (a.source.clone(), a.kind.clone(), a.from.clone()),
                    a.to.clone(),
                )
            })
            .collect();
        Composer {
            members,
            vocabulary,
            aliases,
        }
    }

    /// The valid members, with their manifests and derived state.
    fn valid(&self) -> impl Iterator<Item = (&str, &'a Manifest, &'a Derived)> + '_ {
        self.members
            .iter()
            .filter_map(|(p, b)| match (&b.manifest, &b.derived) {
                (Some(m), Some(d)) => Some((p.as_str(), m, d)),
                _ => None,
            })
    }

    /// Catalog key for one source's kind: the term when merged, else `Term@source`.
    fn place(&self, source: &str, kind: &str) -> (String, bool) {
        match self.vocabulary.term_of(source, kind) {
            Some(t) if t.merged() => (t.name.clone(), true),
            Some(t) => (format!("{}@{}", t.name, label(source)), false),
            None => (kind.to_owned(), true),
        }
    }

    fn canonical(&self, source: &str, kind: &str, id: &str) -> String {
        self.aliases
            .get(&(source.to_owned(), kind.to_owned(), id.to_owned()))
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    }

    /// One row per entity per catalog key, its fields merged across sources, with conflicts.
    fn catalog(&self) -> (BTreeMap<String, BTreeMap<String, Value>>, Vec<Value>) {
        let mut catalog: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
        let mut conflicts = Vec::new();
        for (source, m, d) in self.valid() {
            for (own_id, e) in &d.entities {
                let id = self.canonical(source, &e.kind, own_id);
                let namespaces: BTreeSet<String> = m
                    .kinds
                    .iter()
                    .filter(|k| k.name == e.kind)
                    .flat_map(|k| k.fields.values().filter_map(|f| f.namespace.clone()))
                    .collect();
                let slot = catalog
                    .entry(self.place(source, &e.kind).0)
                    .or_default()
                    .entry(id.clone())
                    .or_insert_with(
                        || json!({"sources": [], "kinds": {}, "fields": {}, "provenance": {}}),
                    );
                if let Some(list) = slot["sources"].as_array_mut() {
                    list.push(label(source).into());
                }
                slot["kinds"][label(source)] = e.kind.clone().into();
                // An aliased record keeps its own id, so readers can find it in its source.
                if *own_id != id {
                    slot["ids"][label(source)] = own_id.clone().into();
                }
                let mut fields = slot["fields"].as_object().cloned().unwrap_or_default();
                let mut provenance = slot["provenance"].as_object().cloned().unwrap_or_default();
                let mut local = Vec::new();
                merge_fields(
                    &mut fields,
                    &e.fields,
                    &namespaces,
                    label(source),
                    &mut provenance,
                    &mut local,
                );
                slot["fields"] = fields.into();
                slot["provenance"] = provenance.into();
                let term = self.place(source, &e.kind).0;
                conflicts.extend(local.into_iter().map(|mut c| {
                    c["entity"] = id.clone().into();
                    c["term"] = term.clone().into();
                    c
                }));
            }
        }
        (catalog, conflicts)
    }

    /// Every member's scorecards, with results keyed by canonical entity and counted by level.
    fn scores(&self) -> Vec<Value> {
        let mut scores = Vec::new();
        for (source, m, d) in self.valid() {
            for card in &m.scorecards {
                let (term, merged) = self.place(source, &card.kind);
                let results: Map<String, Value> = d
                    .scores
                    .get(&card.name)
                    .into_iter()
                    .flatten()
                    .map(|(id, sc)| {
                        (
                            self.canonical(source, &card.kind, id),
                            sc.level.clone().into(),
                        )
                    })
                    .collect();
                let mut by_level: BTreeMap<String, u64> = BTreeMap::new();
                for l in results.values().filter_map(Value::as_str) {
                    *by_level.entry(l.to_owned()).or_default() += 1;
                }
                let count = |skip: &[&str]| {
                    results
                        .values()
                        .filter(|l| !skip.contains(&l.as_str().unwrap_or("")))
                        .count()
                };
                scores.push(json!({
                    "source": label(source), "scorecard": card.name, "owner": card.owner,
                    "kind": card.kind, "term": term, "merged": merged, "levels": card.levels,
                    "results": results, "byLevel": by_level,
                    "scored": count(&["skipped"]), "passing": count(&["skipped", "none"]),
                }));
            }
        }
        scores
    }

    /// Catalog aliases that point at nothing: an unknown source, a record the source doesn't
    /// have, a target the parent doesn't have, or two kinds that differ.
    fn alias_findings(&self, aliases: &[scenario::Alias]) -> Vec<Finding> {
        let mut out = Vec::new();
        let target = self
            .members
            .iter()
            .find(|(p, _)| p.is_empty())
            .and_then(|(_, b)| b.derived.as_ref());
        for a in aliases {
            let finding = |code, message: String| Finding {
                severity: Severity::Error,
                code,
                term: a.kind.clone(),
                sources: vec![a.source.clone()],
                message,
            };
            let from = self
                .members
                .iter()
                .find(|(p, _)| *p == a.source)
                .map(|(_, b)| b);
            let Some(from) = from else {
                out.push(finding(
                    "alias.source",
                    format!("no portal at {} below this one", a.source),
                ));
                continue;
            };
            match from.derived.as_ref().and_then(|d| d.entities.get(&a.from)) {
                None => out.push(finding(
                    "alias.from",
                    format!("{} has no entity {}", a.source, a.from),
                )),
                Some(e) if e.kind != a.kind => out.push(finding(
                    "alias.kind",
                    format!(
                        "{} is a {} in {}, not a {}",
                        a.from, e.kind, a.source, a.kind
                    ),
                )),
                Some(_) => {}
            }
            match target.and_then(|d| d.entities.get(&a.to)) {
                None => out.push(finding(
                    "alias.to",
                    format!("this portal has no entity {}", a.to),
                )),
                Some(e) if e.kind != a.kind => out.push(finding(
                    "alias.kind",
                    format!("{} is a {} here, not a {}", a.to, e.kind, a.kind),
                )),
                Some(_) => {}
            }
        }
        out
    }

    fn terms(&self) -> Map<String, Value> {
        self.vocabulary
            .terms
            .iter()
            .map(|t| {
                let sources: Vec<&str> = t.uses.iter().map(|u| label(&u.source)).collect();
                (t.name.clone(), json!({"meaning": t.meaning, "steward": t.steward, "uses": t.uses, "sources": sources}))
            })
            .collect()
    }
}

/// One warning per field two sources gave different values for one entity: the first is kept.
fn conflict_findings(conflicts: &[Value]) -> Vec<Finding> {
    conflicts
        .iter()
        .map(|c| {
            let text = |k: &str| c[k].as_str().unwrap_or_default().to_owned();
            Finding {
                severity: Severity::Warning,
                code: "entity.conflict",
                term: text("term"),
                sources: vec![text("kept"), text("dropped")],
                message: format!(
                    "{} has different values for {} in {} and {}; {}'s is kept",
                    text("entity"),
                    text("field"),
                    text("kept"),
                    text("dropped"),
                    text("kept")
                ),
            }
        })
        .collect()
}

/// The federated view a portal with children composes from itself and the portals below it.
fn view(s: &Scenario, key: &str, built: &BTreeMap<String, Built>) -> Value {
    let c = Composer::new(s, key, built);
    let (catalog, conflicts) = c.catalog();
    let invalid: Vec<&String> = c
        .members
        .iter()
        .filter(|(_, b)| b.manifest.is_none())
        .map(|(p, _)| p)
        .collect();
    let mut findings = c.vocabulary.findings.clone();
    findings.extend(c.alias_findings(&s.portals[key].aliases));
    findings.extend(conflict_findings(&conflicts));
    findings.sort_by(|a, b| (a.severity, &a.term, a.code).cmp(&(b.severity, &b.term, b.code)));
    json!({
        "portal": key,
        "sources": c.members.iter().map(|(p, _)| label(p)).collect::<Vec<_>>(),
        "invalidSources": invalid,
        "terms": c.terms(),
        "findings": findings,
        "catalog": catalog,
        "conflicts": conflicts,
        "scores": c.scores(),
    })
}

/// Run a scenario as a viewer who may not see the `hidden` portals. Those portals, and every
/// portal composed through them, are removed before anything is built, so no count, term meaning,
/// finding or score is computed from them. Catalog and term aliases that name a removed source go
/// too, and so do the assertions, which describe the whole organization.
pub fn evaluate_visible(s: &Scenario, hidden: &BTreeSet<String>) -> Value {
    if hidden.is_empty() {
        return evaluate(s);
    }
    let through_hidden = |key: &str| {
        let mut at = Some(key);
        while let Some(k) = at {
            if hidden.contains(k) {
                return true;
            }
            at = s.portals.get(k).and_then(|p| p.parent.as_deref());
        }
        false
    };
    let removed: BTreeSet<&str> = s
        .portals
        .keys()
        .map(String::as_str)
        .filter(|k| through_hidden(k))
        .collect();
    let gone = |path: &str| path.split('/').any(|segment| removed.contains(segment));
    let mut visible = s.clone();
    visible.portals.retain(|k, _| !removed.contains(k.as_str()));
    visible.assertions.clear();
    for p in visible.portals.values_mut() {
        p.aliases.retain(|a| !gone(&a.source));
        for t in p.terms.values_mut() {
            t.aliases.retain(|source, _| !gone(source));
        }
    }
    let mut out = evaluate(&visible);
    // Readers of the result know which portals it leaves out (`seikika_api::view::federated`).
    out["hidden"] = hidden.iter().cloned().collect::<Vec<_>>().into();
    out
}

/// Run a scenario: build every portal, compose every parent's view, evaluate assertions. With
/// `squads.count` above one, run it with that many squads and check the invariants that hold
/// for any number instead of the scenario's own assertions.
pub fn evaluate(s: &Scenario) -> Value {
    let issues = issues::structure(s);
    if issues.iter().any(|i| i.severity == issues::Severity::Error) {
        let errors: Vec<&str> = issues
            .iter()
            .filter(|i| i.severity == issues::Severity::Error)
            .map(|i| i.message.as_str())
            .collect();
        return json!({"ok": false, "name": s.name, "scenarioErrors": errors, "issues": issues});
    }
    let mut out = match s.squads.as_ref().filter(|q| q.count > 1) {
        None => evaluate_one(s),
        Some(sq) => {
            let n = sq.count.min(squads::MAX);
            let base = evaluate_one(&squads::scale(s, 1));
            let mut scaled = evaluate_one(&squads::scale(s, n));
            let checks = squads::checks(&base, &scaled, sq, n);
            scaled["squads"]["count"] = n.into();
            scaled["ok"] = checks.iter().all(|c| c["passed"] == true).into();
            scaled["assertions"] = checks.into();
            scaled["issues"] = base["issues"].clone();
            scaled
        }
    };
    let mut all = serde_json::to_value(&issues)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    all.extend(out["issues"].as_array().cloned().unwrap_or_default());
    out["issues"] = all.into();
    out
}

fn evaluate_one(s: &Scenario) -> Value {
    let order = tree_order(s);
    let built: BTreeMap<String, Built> = order.iter().map(|k| (k.clone(), build(s, k))).collect();
    let portals: Map<String, Value> = order
        .iter()
        .map(|k| (k.clone(), portal_json(s, &built[k])))
        .collect();
    let views: Map<String, Value> = order
        .iter()
        .filter(|k| {
            s.portals
                .values()
                .any(|p| p.parent.as_deref() == Some(k.as_str()))
        })
        .map(|k| (k.clone(), view(s, k, &built)))
        .collect();
    let teams: Map<String, Value> = s
        .teams
        .iter()
        .map(|t| (t.id.clone(), serde_json::to_value(t).unwrap_or_default()))
        .collect();
    let packages: Map<String, Value> = s
        .packages
        .iter()
        .map(|(k, p)| {
            (
                k.clone(),
                json!({"name": p.name.clone().unwrap_or_else(|| k.clone()), "owner": Scenario::group(&p.owner),
                       "team": p.owner, "version": p.version, "description": p.description,
                       "kinds": names(&p.manifest, "kinds", "name"),
                       "extensions": p.manifest.get("kindExtensions").and_then(Value::as_array).into_iter().flatten()
                           .map(|e| json!({"kind": e.get("kind"), "namespace": e.get("namespace")})).collect::<Vec<_>>(),
                       "scorecards": names(&p.manifest, "scorecards", "name")}),
            )
        })
        .collect();
    let mut out = json!({
        "name": s.name, "title": s.title, "pattern": s.pattern, "summary": s.summary,
        "story": s.story, "highlights": s.highlights, "capabilities": s.capabilities,
        "recognize": s.recognize, "grouping": s.grouping, "squads": s.squads,
        "references": s.references, "teams": teams, "teamOrder": s.teams.iter().map(|t| &t.id).collect::<Vec<_>>(),
        "packages": packages, "order": order, "portals": portals, "views": views,
    });
    let declared: BTreeSet<String> = built
        .values()
        .flat_map(|b| declared_records(&b.document))
        .collect();
    out["issues"] = serde_json::to_value(issues::unread_world(s, &declared)).unwrap_or_default();
    let assertions = assert_all(s, &out);
    let ok = assertions.iter().all(|a| a["passed"] == true);
    out["assertions"] = assertions.into();
    out["ok"] = ok.into();
    out
}

fn assert_all(s: &Scenario, out: &Value) -> Vec<Value> {
    let org = ExprValue::from_json(out);
    let portals = ExprValue::from_json(&out["portals"]);
    let views = ExprValue::from_json(&out["views"]);
    let teams = ExprValue::from_json(&out["teams"]);
    let vars = [
        ("org", &org),
        ("portals", &portals),
        ("views", &views),
        ("teams", &teams),
    ];
    s.assertions
        .iter()
        .map(|a| {
            let result = Expr::compile(&a.expect).and_then(|e| e.eval(&vars));
            match result {
                Ok(v) if v.as_bool() == Some(true) => json!({"name": a.name, "expect": a.expect, "passed": true}),
                Ok(v) => json!({"name": a.name, "expect": a.expect, "passed": false,
                                "error": format!("evaluated to {}", v.to_json().unwrap_or(Value::Null))}),
                Err(e) => json!({"name": a.name, "expect": a.expect, "passed": false, "error": e}),
            }
        })
        .collect()
}

/// The reviewable core of a result, kept as a golden file: validity, diagnostics, scores,
/// vocabulary and catalog membership. Stories and field values stay out so prose edits don't churn.
pub fn summary(result: &Value) -> Value {
    let portals: Map<String, Value> = result["portals"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, p)| {
            let codes: Vec<Value> = p["diagnostics"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|d| {
                    json!(format!(
                        "{} {}",
                        d["code"].as_str().unwrap_or(""),
                        d["path"].as_str().unwrap_or("")
                    ))
                })
                .collect();
            (
                k.clone(),
                json!({"valid": p["valid"], "diagnostics": codes, "scores": p["scores"]}),
            )
        })
        .collect();
    let views: Map<String, Value> = result["views"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let terms: Map<String, Value> = v["terms"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(t, d)| (t.clone(), json!(format!("{} {}", d["meaning"].as_str().unwrap_or(""), d["sources"]))))
                .collect();
            let findings: Vec<Value> = v["findings"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|f| json!(format!("{} {} {}", f["severity"].as_str().unwrap_or(""), f["code"].as_str().unwrap_or(""), f["term"].as_str().unwrap_or(""))))
                .collect();
            let catalog: Map<String, Value> = v["catalog"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(t, ids)| (t.clone(), json!(ids.as_object().map(|o| o.keys().collect::<Vec<_>>()))))
                .collect();
            (k.clone(), json!({"terms": terms, "findings": findings, "catalog": catalog, "conflicts": v["conflicts"].as_array().map_or(0, Vec::len)}))
        })
        .collect();
    json!({"portals": portals, "views": views,
           "assertions": result["assertions"].as_array().map(|a| a.iter().filter(|x| x["passed"] == true).count())})
}
