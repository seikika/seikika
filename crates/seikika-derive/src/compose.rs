//! Composing a federation: each portal's facts and, for a parent, the view across the portals
//! below it (what each term means there, the merged catalog, conflicts and scores), from built
//! portals and their places in the tree. The organization scenarios (`seikika-org`) and
//! `seikika report --tree` both compose with this code (docs/design/enterprise-federation.md,
//! entity-pages.md §8).

use crate::Derived;
use seikika_model::Manifest;
use seikika_model::vocabulary::{Finding, Participant, Severity, TermDecl, Vocabulary};
use seikika_store::InputSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One built portal: its manifest document and, when valid, its typed manifest and derived state.
pub struct Built {
    /// The portal key.
    pub key: String,
    /// The merged manifest document: built from a scenario, or loaded from a checkout.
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

/// A child record that is one of the parent's entities (`federation.catalogAliases`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Alias {
    /// Source path below this portal, e.g. `startup` or `startup/web`.
    pub source: String,
    /// The kind shared by the child record and the parent entity.
    pub kind: String,
    /// The child's entity id.
    pub from: String,
    /// The parent's entity id.
    pub to: String,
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
            let mut row = json!({"name": k.name, "owner": k.owner, "fields": fields,
                   "extensible": k.extensible.unwrap_or(true)});
            if !k.implements.is_empty() {
                row["implements"] = json!(k.implements);
            }
            row
        })
        .collect()
}

fn portal_json(place: &Place, children: Vec<&str>, b: &Built) -> Value {
    let mut out = json!({
        "key": place.key, "title": place.title,
        "owner": place.owner, "team": place.team,
        "parent": place.parent, "children": children, "includes": place.includes,
        "valid": b.manifest.is_some(), "diagnostics": b.diagnostics,
        "records": b.inputs.records.len(),
    });
    if let (Some(m), Some(d)) = (&b.manifest, &b.derived) {
        definitions_json(&mut out, b, m);
        derived_json(&mut out, d);
    }
    out
}

/// A portal's place in an organization: its key and path segment, its parent, who runs it, the
/// packages it includes, and what it declares for the portals below it. A scenario gives one for
/// each of its portals (`seikika_org::place`); `seikika report --tree` gives one for each portal of a real
/// checkout, so both compose with the same code.
#[derive(Debug, Clone)]
pub struct Place {
    /// The portal's key in the result's `portals`.
    pub key: String,
    /// Its segment in a source path below its parent (the component's key).
    pub segment: String,
    /// The key of the portal that composes it; none for a root.
    pub parent: Option<String>,
    /// The title people read.
    pub title: String,
    /// The owning group, `group:<team>`.
    pub owner: String,
    /// The team that runs it.
    pub team: String,
    /// Each included package: `{key, name, version, owner}`.
    pub includes: Vec<Value>,
    /// `federation.terms` for the portals below it.
    pub terms: BTreeMap<String, TermDecl>,
    /// `federation.strictTerms`.
    pub strict_terms: bool,
    /// `federation.catalogAliases`, each source as a path below it.
    pub aliases: Vec<Alias>,
}

/// The source path of `key` below `ancestor`, by path segments: `""` for itself.
fn path_below(places: &BTreeMap<String, Place>, ancestor: &str, key: &str) -> Option<String> {
    let mut path = Vec::new();
    let mut at = key;
    while at != ancestor {
        let place = places.get(at)?;
        path.push(place.segment.as_str());
        at = place.parent.as_deref()?;
    }
    path.reverse();
    Some(path.join("/"))
}

/// Every portal's facts and every parent's composed view, for portals in tree `order` (each
/// parent before its children): `{portals, views}`. A parent's view also maps each source path
/// to its portal key (`members`), since a real tree's keys need not be its path segments.
pub fn compose(
    order: &[String],
    places: &BTreeMap<String, Place>,
    built: &BTreeMap<String, Built>,
) -> Value {
    composed(order, places, built, None)
}

/// As [`compose`], with only `viewer`'s composed view: what one portal publishes. Each parent's
/// view lists every portal below it, so composing them all grows with depth times size.
pub fn compose_view(
    order: &[String],
    places: &BTreeMap<String, Place>,
    built: &BTreeMap<String, Built>,
    viewer: &str,
) -> Value {
    composed(order, places, built, Some(viewer))
}

fn composed(
    order: &[String],
    places: &BTreeMap<String, Place>,
    built: &BTreeMap<String, Built>,
    only: Option<&str>,
) -> Value {
    let children = |key: &str| -> Vec<&str> {
        order
            .iter()
            .filter(|k| places[k.as_str()].parent.as_deref() == Some(key))
            .map(String::as_str)
            .collect()
    };
    let portals: Map<String, Value> = order
        .iter()
        .map(|k| (k.clone(), portal_json(&places[k], children(k), &built[k])))
        .collect();
    let views: Map<String, Value> = order
        .iter()
        .filter(|k| only.is_none_or(|v| v == k.as_str()) && !children(k).is_empty())
        .map(|k| (k.clone(), view(order, places, built, k)))
        .collect();
    json!({"portals": portals, "views": views})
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
    if !m.traits.is_empty() {
        out["traits"] = json!(m.traits);
    }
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
            let mut row = json!({"name": c.name, "kind": c.target_label(), "owner": c.owner, "levels": c.levels,
                   "title": c.title, "rules": rules, "package": package_of(2, &c.name)});
            if let Some(target) = &c.target_trait {
                row["trait"] = json!(target);
                row["targetKinds"] = json!(m.kinds.iter().filter(|k| c.targets_kind(k))
                    .map(|k| k.name.as_str()).collect::<BTreeSet<_>>());
            }
            row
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
    let per_card = |f: &dyn Fn(&crate::Score) -> Option<Value>| -> Value {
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
    fn new(
        order: &[String],
        places: &BTreeMap<String, Place>,
        built: &'a BTreeMap<String, Built>,
        key: &str,
    ) -> Self {
        let place = &places[key];
        let members: Vec<(String, &Built)> = order
            .iter()
            .filter_map(|k| path_below(places, key, k).map(|p| (p, &built[k])))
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
            .filter_map(|(p, b)| places.get(&b.key).map(|place| (p.clone(), &place.terms)))
            .collect();
        let vocabulary = seikika_model::vocabulary::compose(
            &participants,
            &place.terms,
            &below,
            place.strict_terms,
            place.parent.is_some(),
        );
        let aliases = place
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
                let (term, merged) = self.place(source, card.target_label());
                let results: Map<String, Value> = d
                    .scores
                    .get(&card.name)
                    .into_iter()
                    .flatten()
                    .map(|(id, sc)| {
                        (
                            self.canonical(
                                source,
                                d.entities
                                    .get(id)
                                    .map_or(card.kind.as_str(), |e| e.kind.as_str()),
                                id,
                            ),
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
                let mut row = json!({
                    "source": label(source), "scorecard": card.name, "owner": card.owner,
                    "kind": card.target_label(), "term": term, "merged": merged, "levels": card.levels,
                    "results": results, "byLevel": by_level,
                    "scored": count(&["skipped"]), "passing": count(&["skipped", "none"]),
                });
                if let Some(name) = &card.target_trait {
                    row["trait"] = json!(name);
                    row["terms"] = json!(
                        m.kinds
                            .iter()
                            .filter(|k| card.targets_kind(k))
                            .map(|k| self.place(source, &k.name).0)
                            .collect::<BTreeSet<_>>()
                    );
                }
                scores.push(row);
            }
        }
        scores
    }

    /// Catalog aliases that point at nothing: an unknown source, a record the source doesn't
    /// have, a target the parent doesn't have, or two kinds that differ.
    fn alias_findings(&self, aliases: &[Alias]) -> Vec<Finding> {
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
fn view(
    order: &[String],
    places: &BTreeMap<String, Place>,
    built: &BTreeMap<String, Built>,
    key: &str,
) -> Value {
    let c = Composer::new(order, places, built, key);
    let (catalog, conflicts) = c.catalog();
    let invalid: Vec<&String> = c
        .members
        .iter()
        .filter(|(_, b)| b.manifest.is_none())
        .map(|(p, _)| p)
        .collect();
    let mut findings = c.vocabulary.findings.clone();
    findings.extend(c.alias_findings(&places[key].aliases));
    findings.extend(conflict_findings(&conflicts));
    findings.sort_by(|a, b| (a.severity, &a.term, a.code).cmp(&(b.severity, &b.term, b.code)));
    let members: Map<String, Value> = c
        .members
        .iter()
        .map(|(p, b)| (label(p).to_owned(), b.key.clone().into()))
        .collect();
    json!({
        "portal": key,
        "sources": c.members.iter().map(|(p, _)| label(p)).collect::<Vec<_>>(),
        "members": members,
        "invalidSources": invalid,
        "terms": c.terms(),
        "findings": findings,
        "catalog": catalog,
        "conflicts": conflicts,
        "scores": c.scores(),
    })
}
