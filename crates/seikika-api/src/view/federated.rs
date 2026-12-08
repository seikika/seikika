//! Federated entity pages (entity-pages.md §3 v2 keys, §8): one portal's view of entities that
//! many portals describe, as one viewer sees it.
//!
//! The input is the federation engine's result (`seikika_org::evaluate`): each portal's own
//! entities, scorecards and results, and each parent's composed view. The output is a report in
//! the shape the report UI reads, whose `views` carry the v2 keys: `term`, `sources`,
//! `namespaces`, `reported`, `results`, `findings` and `foreign`.
//!
//! For a restricted viewer, evaluate with `seikika_org::evaluate_visible`, which removes the
//! hidden portals, and everything composed through them, before the engine counts, merges or
//! words anything (principle 9). The builder filters again by source path as a second guard: a
//! source is visible only when every portal on its path is.

use super::next::next_step;
use seikika_model::manifest::Scorecard;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The portal a source path names: `self` is the viewing portal, and a path below it is the portal
/// its composed view lists under that path (`members`). A scenario's portal keys are their path
/// segments, so `web/ui-kit` is `ui-kit` when the view lists no members.
fn portal_of<'a>(view: &'a Value, viewing: &'a str, source: &'a str) -> &'a str {
    match source {
        "self" | "" => viewing,
        path => view["members"][path]
            .as_str()
            .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path)),
    }
}

/// One portal's view of the federation, for one viewer.
struct Federated<'a> {
    result: &'a Value,
    portal: &'a str,
    hidden: &'a BTreeSet<String>,
}

/// An entity in the viewing portal's catalog: its term, the catalog key it sits under, and the
/// visible sources that report it, primary first.
struct Listed<'a> {
    term: String,
    key: &'a str,
    id: &'a str,
    /// The page's id: the entity's id, or for a distinct term defined below this portal
    /// `@<source path>/<id>`, as a federated report prefixes a child's entities.
    page: String,
    sources: Vec<String>,
    kinds: BTreeMap<String, String>,
    /// A source's own id for the entity, where a catalog alias filed it under another.
    ids: BTreeMap<String, String>,
}

impl Listed<'_> {
    /// The id the source itself gives the entity.
    fn id_in(&self, source: &str) -> &str {
        self.ids.get(source).map_or(self.id, String::as_str)
    }
}

/// The report a viewer gets for one portal: every entity it lists, laid out by the guide template
/// with the federation blocks. The portals hidden from the viewer are the ones the result was
/// evaluated without (`seikika_org::evaluate_visible` records them as `hidden`), so a result the
/// engine computed with them cannot be paired with a viewer who may not see them.
pub fn federated_report(result: &Value, portal: &str) -> Value {
    let hidden: BTreeSet<String> = result["hidden"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let f = Federated {
        result,
        portal,
        hidden: &hidden,
    };
    f.report()
}

/// What a parent's report adds to the pages its report UI already builds: `pages`, each listed
/// entity's federation keys (`term`, `sources`, `namespaces`, `findings`, `foreign`, `reported`
/// and `owner`) once, and `views`, for each source path below the portal (`""` for itself) and
/// the id that source gives the entity, `{page, results}`: the index of its page and, keyed by
/// the source's own scorecard names, how the definitions that source runs agree. The UI flattens
/// each child's own report under its path and lays these over the matching page, so a child's
/// entity shows who else reports it and whether they agree. A page is shared rather than
/// repeated per source, since an entity many portals report would otherwise be written once
/// per portal with every portal in it.
pub fn federated_overlay(result: &Value, portal: &str) -> Value {
    let hidden: BTreeSet<String> = result["hidden"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let f = Federated {
        result,
        portal,
        hidden: &hidden,
    };
    f.overlay()
}

impl<'a> Federated<'a> {
    /// The federation keys of every listed entity, by source path and that source's own id.
    fn overlay(&self) -> Value {
        let namespaces = self.namespaces();
        let view = &self.result["views"][self.portal];
        // A portal key's source path, from the composed view's `members`.
        let paths: BTreeMap<String, String> = view["members"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(path, key)| {
                let path = if path == "self" { "" } else { path.as_str() };
                Some((key.as_str()?.to_owned(), path.to_owned()))
            })
            .collect();
        let mut scratch = Report::default();
        let mut out: BTreeMap<String, serde_json::Map<String, Value>> = BTreeMap::new();
        let mut pages = Vec::new();
        for listed in self.listed() {
            let mut page = self.entity(&listed, &namespaces, &mut scratch);
            // Next steps stay the source's own: its report already says them.
            let cards = page
                .as_object_mut()
                .and_then(|o| {
                    o.remove("next");
                    o.remove("results")
                })
                .unwrap_or(Value::Null);
            let index = pages.len();
            pages.push(page);
            for source in &listed.sources {
                let Some(path) = paths.get(source) else {
                    continue;
                };
                let mut keys = json!({"page": index});
                let results: serde_json::Map<String, Value> = cards
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, r)| {
                        r["sources"]
                            .as_array()
                            .is_some_and(|l| l.iter().any(|x| x["portal"] == source.as_str()))
                    })
                    .map(|(key, r)| (base_card(key).to_owned(), r.clone()))
                    .collect();
                if !results.is_empty() {
                    keys["results"] = results.into();
                }
                out.entry(path.clone())
                    .or_default()
                    .insert(listed.id_in(source).to_owned(), keys);
            }
        }
        json!({"pages": pages, "views": out})
    }

    fn portal_json(&self, key: &str) -> &'a Value {
        &self.result["portals"][key]
    }

    fn visible(&self, key: &str) -> bool {
        key == self.portal || !self.hidden.contains(key)
    }

    /// Whether every portal on a source path (`self`, `web/ui-kit`) is visible.
    fn visible_path(&self, path: &str) -> bool {
        if matches!(path, "self" | "") {
            return true;
        }
        let view = &self.result["views"][self.portal];
        let mut prefix = String::new();
        path.split('/').all(|segment| {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            self.visible(portal_of(view, self.portal, &prefix))
        })
    }

    /// The entities the portal lists: its composed view's catalog, or a leaf's own entities.
    fn listed(&self) -> Vec<Listed<'a>> {
        let view = &self.result["views"][self.portal];
        let Some(catalog) = view["catalog"].as_object() else {
            return self.own_entities();
        };
        let mut out = Vec::new();
        for (key, entities) in catalog {
            let term = key.split('@').next().unwrap_or(key).to_owned();
            // A distinct term's qualifier is a source path; a hidden portal on it hides the term.
            if key
                .split_once('@')
                .is_some_and(|(_, q)| !self.visible_path(q))
            {
                continue;
            }
            for (id, entry) in entities.as_object().into_iter().flatten() {
                let sources: Vec<String> = entry["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|s| self.visible_path(s))
                    .map(|s| {
                        portal_of(&self.result["views"][self.portal], self.portal, s).to_owned()
                    })
                    .collect();
                if sources.is_empty() {
                    continue;
                }
                let kinds = entry["kinds"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(s, k)| {
                        (
                            portal_of(&self.result["views"][self.portal], self.portal, s)
                                .to_owned(),
                            string_of(k),
                        )
                    })
                    .collect();
                let ids = entry["ids"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(s, i)| {
                        (
                            portal_of(&self.result["views"][self.portal], self.portal, s)
                                .to_owned(),
                            string_of(i),
                        )
                    })
                    .collect();
                let page = match key.split_once('@') {
                    Some((_, q)) if q != "self" => format!("@{q}/{id}"),
                    _ => id.clone(),
                };
                out.push(Listed {
                    term: term.clone(),
                    key,
                    id,
                    page,
                    sources,
                    kinds,
                    ids,
                });
            }
        }
        out
    }

    fn own_entities(&self) -> Vec<Listed<'a>> {
        let entities = self.portal_json(self.portal)["entities"].as_object();
        entities
            .into_iter()
            .flatten()
            .map(|(id, e)| {
                let kind = string_of(&e["kind"]);
                Listed {
                    term: kind.clone(),
                    key: e["kind"].as_str().unwrap_or_default(),
                    id,
                    page: id.clone(),
                    sources: vec![self.portal.to_owned()],
                    kinds: BTreeMap::from([(self.portal.to_owned(), kind)]),
                    ids: BTreeMap::new(),
                }
            })
            .collect()
    }

    /// The portals in this view: the viewing portal and the visible portals it composes.
    fn members(&self) -> Vec<String> {
        let sources = self.result["views"][self.portal]["sources"].as_array();
        let mut out = vec![self.portal.to_owned()];
        for s in sources.into_iter().flatten().filter_map(Value::as_str) {
            let key = portal_of(&self.result["views"][self.portal], self.portal, s);
            if self.visible_path(s) && !out.iter().any(|k| k == key) {
                out.push(key.to_owned());
            }
        }
        out
    }

    /// Every namespace a portal in this view extends a kind with. Each card reads its definition
    /// from the entity's own sources (`extension`), since sources may run different versions.
    fn namespaces(&self) -> BTreeSet<String> {
        self.members()
            .iter()
            .flat_map(|key| {
                self.portal_json(key)["extensions"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .map(|e| string_of(&e["namespace"]))
            .collect()
    }

    /// The source's own extension that adds the namespace to the kind it reports the entity as.
    fn extension(&self, listed: &Listed, source: &str, ns: &str) -> Option<&'a Value> {
        let kind = listed.kinds.get(source).unwrap_or(&listed.term);
        self.portal_json(source)["extensions"]
            .as_array()?
            .iter()
            .find(|e| e["namespace"] == ns && e["kind"] == kind.as_str())
    }

    /// One source's own fields for the entity, flattened to `field` and `namespace.field`.
    fn reported_by(
        &self,
        source: &str,
        listed: &Listed,
        namespaces: &BTreeSet<String>,
    ) -> Map<String, Value> {
        let fields = &self.portal_json(source)["entities"][listed.id_in(source)]["fields"];
        let mut out = Map::new();
        for (name, value) in fields.as_object().into_iter().flatten() {
            match value.as_object().filter(|_| namespaces.contains(name)) {
                Some(inner) => {
                    for (field, v) in inner {
                        out.insert(format!("{name}.{field}"), v.clone());
                    }
                }
                None => {
                    out.insert(name.clone(), value.clone());
                }
            }
        }
        out
    }

    fn report(&self) -> Value {
        let namespaces = self.namespaces();
        let mut report = Report::default();
        for listed in self.listed() {
            let page = self.entity(&listed, &namespaces, &mut report);
            report.views.insert(listed.page.clone(), page);
            report
                .catalog
                .entry(listed.term.clone())
                .or_default()
                .push(listed.page.clone());
        }
        report.into_json(self)
    }

    /// One entity: its merged fields and its view facts, adding its scores to the report.
    fn entity(&self, listed: &Listed, namespaces: &BTreeSet<String>, report: &mut Report) -> Value {
        let by_source: Vec<(String, Map<String, Value>)> = listed
            .sources
            .iter()
            .map(|s| (s.clone(), self.reported_by(s, listed, namespaces)))
            .collect();
        let (merged, reported) = merge(&by_source);
        report.entities.insert(
            listed.page.clone(),
            json!({"kind": listed.term, "fields": nest(&merged, namespaces)}),
        );
        let results = self.results(listed, report);
        let mut view = json!({
            "owner": self.owner(listed),
            "term": self.term(listed),
            "sources": self.sources(listed),
            "namespaces": self.namespace_cards(listed, &merged, namespaces),
            "findings": self.findings(listed),
            "foreign": self.foreign(listed, &by_source),
            "reported": reported,
            "results": results.cards,
            "next": results.next,
        });
        prune(&mut view);
        view
    }

    /// The hero's owner: the term's steward or the kind's owner, with the team that reports it.
    fn owner(&self, listed: &Listed) -> Value {
        let primary = self.portal_json(&listed.sources[0]);
        let steward = &self.result["views"][self.portal]["terms"][&listed.term]["steward"];
        let kind_owner = primary["kinds"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|k| {
                k["name"]
                    == listed
                        .kinds
                        .get(&listed.sources[0])
                        .map(String::as_str)
                        .unwrap_or(&listed.term)
            })
            .map(|k| k["owner"].clone());
        let (owner, source) = match (steward.as_str(), kind_owner) {
            (Some(s), _) => (json!(s), "steward"),
            (None, Some(o)) if !o.is_null() => (o, "kind"),
            _ => (primary["owner"].clone(), "portal"),
        };
        json!({"owner": owner, "source": source, "team": primary["team"]})
    }

    /// What the word means here: shared, distinct or unique, who stewards it, and what each
    /// visible source calls it.
    fn term(&self, listed: &Listed) -> Value {
        let t = &self.result["views"][self.portal]["terms"][&listed.term];
        if t.is_null() {
            return Value::Null;
        }
        let uses: Vec<Value> = listed
            .sources
            .iter()
            .map(|s| json!({"portal": s, "kind": listed.kinds.get(s).unwrap_or(&listed.term)}))
            .collect();
        let qualifier = listed
            .key
            .split_once('@')
            .map(|(_, q)| portal_of(&self.result["views"][self.portal], self.portal, q));
        // A distinct or colliding word needs a second visible definition; when the viewer sees
        // only one, the page says it is that portal's own kind rather than hint at a hidden one.
        let defined_by = t["sources"].as_array().map_or(0, |s| {
            s.iter()
                .filter_map(Value::as_str)
                .filter(|p| self.visible_path(p))
                .count()
        });
        let meaning = match t["meaning"].as_str() {
            Some("distinct" | "collision") if defined_by < 2 => json!("unique"),
            _ => t["meaning"].clone(),
        };
        json!({"name": listed.term, "meaning": meaning, "steward": t["steward"],
               "qualifier": qualifier, "uses": uses})
    }

    /// Each visible portal that reports the entity: who runs it, the kind it uses, its packages.
    fn sources(&self, listed: &Listed) -> Value {
        listed
            .sources
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let p = self.portal_json(s);
                let packages: Vec<Value> = p["includes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|i| json!({"name": i["name"], "version": i["version"]}))
                    .collect();
                json!({"portal": s, "title": p["title"], "team": p["team"], "owner": p["owner"],
                       "kind": listed.kinds.get(s).unwrap_or(&listed.term),
                       "packages": packages, "primary": i == 0})
            })
            .collect()
    }

    /// One card per namespace the entity has values in, in the viewing portal's order.
    fn namespace_cards(
        &self,
        listed: &Listed,
        merged: &Map<String, (String, Value)>,
        namespaces: &BTreeSet<String>,
    ) -> Value {
        let display = &self.portal_json(self.portal)["display"];
        let names: Vec<&String> = namespaces
            .iter()
            .filter(|ns| merged.keys().any(|k| k.starts_with(&format!("{ns}."))))
            .collect();
        ordered(names, display)
            .into_iter()
            .filter_map(|ns| self.namespace_card(listed, ns, merged))
            .collect()
    }

    /// A namespace's card, as the first source that extends the entity's kind with it defines it,
    /// with the package version each source runs.
    fn namespace_card(
        &self,
        listed: &Listed,
        ns: &str,
        merged: &Map<String, (String, Value)>,
    ) -> Option<Value> {
        let mut first = None;
        let mut versions = Map::new();
        for s in &listed.sources {
            let Some(ext) = self.extension(listed, s, ns) else {
                continue;
            };
            let includes = self.portal_json(s)["includes"].as_array();
            let package = includes
                .into_iter()
                .flatten()
                .find(|i| i["key"] == ext["package"]);
            if let Some(p) = package {
                versions.insert(s.clone(), p["version"].clone());
            }
            if first.is_none() {
                let name = package.map_or_else(|| json!(ns), |p| p["name"].clone());
                first = Some((s, ext, name));
            }
        }
        let (defined_by, ext, package) = first?;
        Some(
            json!({"namespace": ns, "label": ext["display"]["label"].as_str().unwrap_or(ns),
               "owner": ext["owner"], "package": package, "definedBy": defined_by, "versions": versions,
               "facts": card_facts(ext, ns, merged)}),
        )
    }

    /// Federation findings about this entity's term, and conflicts about this entity, that name
    /// only sources the viewer may see.
    fn findings(&self, listed: &Listed) -> Value {
        let view = &self.result["views"][self.portal];
        let finding = |severity: &str, code: &Value, message: &Value, paths: Vec<&str>| {
            paths.iter().all(|s| self.visible_path(s)).then(|| {
                let sources: Vec<&str> = paths
                    .iter()
                    .map(|s| portal_of(&self.result["views"][self.portal], self.portal, s))
                    .collect();
                json!({"severity": severity, "code": code, "message": message, "sources": sources})
            })
        };
        // Conflicts are about one entity; the term's `entity.conflict` findings repeat them for
        // every entity of the term, so they are read from `conflicts` instead.
        let about_term = view["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f["code"] != "entity.conflict")
            .filter(|f| {
                let term = f["term"].as_str().unwrap_or_default();
                term.split(", ").any(|t| t == listed.term)
            })
            .filter_map(|f| {
                let paths = f["sources"]
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                finding(f["severity"].as_str()?, &f["code"], &f["message"], paths)
            });
        let about_entity = view["conflicts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["entity"] == listed.id && c["term"] == listed.key)
            .filter_map(|c| {
                let text = |k: &str| c[k].as_str().unwrap_or_default();
                let message = format!(
                    "{} has different values for {} in {} and {}; {}'s is kept",
                    listed.id,
                    text("field"),
                    text("kept"),
                    text("dropped"),
                    text("kept")
                );
                finding(
                    "warning",
                    &json!("entity.conflict"),
                    &json!(message),
                    vec![text("kept"), text("dropped")],
                )
            });
        about_term.chain(about_entity).collect()
    }

    /// A source that calls the entity by another kind: the fields it reports that the term lacks.
    fn foreign(&self, listed: &Listed, by_source: &[(String, Map<String, Value>)]) -> Value {
        let base: BTreeSet<String> = by_source
            .iter()
            .filter(|(s, _)| listed.kinds.get(s).is_none_or(|k| *k == listed.term))
            .flat_map(|(_, f)| f.keys().cloned())
            .collect();
        by_source
            .iter()
            .filter(|(s, _)| listed.kinds.get(s).is_some_and(|k| *k != listed.term))
            .map(|(s, fields)| {
                let own: Map<String, Value> = fields
                    .iter()
                    .filter(|(k, _)| !base.contains(*k))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                json!({"portal": s, "kind": listed.kinds[s], "fields": own})
            })
            .collect()
    }

    /// Each scorecard's result from every visible source, adding the primary result to the report.
    fn results(&self, listed: &Listed, report: &mut Report) -> Results {
        let mut out = Results::default();
        let mut by_card: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for s in &listed.sources {
            let p = self.portal_json(s);
            for card in p["scorecards"].as_array().into_iter().flatten() {
                let name = string_of(&card["name"]);
                let id = listed.id_in(s);
                let Some(level) = p["scores"][&name][id].as_str() else {
                    continue;
                };
                let outcomes = p["rules"][&name][id].clone();
                // Results are compared only between sources that run the same definition.
                let key = report.definition(card, &listed.term);
                let first = !by_card.contains_key(&key);
                by_card
                    .entry(key.clone())
                    .or_default()
                    .push(json!({"portal": s, "level": level}));
                if first && level != "skipped" {
                    report.add_score(&key, &listed.page, level, &outcomes);
                    if let Some(step) = step(card, level, &outcomes) {
                        out.next.insert(key, step);
                    }
                }
            }
        }
        for (name, sources) in by_card {
            let levels: BTreeSet<&str> =
                sources.iter().filter_map(|r| r["level"].as_str()).collect();
            out.cards.insert(
                name,
                json!({"agreement": levels.len() == 1, "sources": sources}),
            );
        }
        out
    }
}

#[derive(Default)]
struct Results {
    cards: Map<String, Value>,
    next: Map<String, Value>,
}

/// Merge each source's fields, the first source winning, and keep what each source reported
/// where more than one did.
fn merge(by_source: &[(String, Map<String, Value>)]) -> (Map<String, (String, Value)>, Value) {
    let mut merged: Map<String, (String, Value)> = Map::new();
    let mut values: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for (source, fields) in by_source {
        for (k, v) in fields {
            if v.is_null() {
                continue;
            }
            merged
                .entry(k.clone())
                .or_insert_with(|| (source.clone(), v.clone()));
            values
                .entry(k.clone())
                .or_default()
                .insert(source.clone(), v.clone());
        }
    }
    let reported: serde_json::Map<String, Value> = values
        .into_iter()
        .filter(|(_, by)| by.len() > 1)
        .map(|(k, by)| {
            let distinct: BTreeSet<String> = by.values().map(Value::to_string).collect();
            (k, json!({"values": by, "conflict": distinct.len() > 1}))
        })
        .collect();
    (merged, Value::Object(reported))
}

/// Fields by name, each with the source it came from; a plain map, since serde_json's holds only
/// values.
type Map<K, V> = BTreeMap<K, V>;

/// A scorecard's own name from its key in a federated report: `ci-baseline@2` is `ci-baseline`.
fn base_card(key: &str) -> &str {
    match key.rsplit_once('@') {
        Some((name, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => key,
    }
}

/// A JSON string's text, or the JSON for anything else.
fn string_of(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// Merged fields back in the report's shape: a namespace's fields under its name.
fn nest(merged: &Map<String, (String, Value)>, namespaces: &BTreeSet<String>) -> Value {
    let mut out = serde_json::Map::new();
    for (k, (_, v)) in merged {
        match k.split_once('.').filter(|(ns, _)| namespaces.contains(*ns)) {
            Some((ns, field)) => {
                let slot = out.entry(ns).or_insert_with(|| json!({}));
                slot[field] = v.clone();
            }
            None => {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(out)
}

/// The facts a namespace card shows: its display's facts, or every field it has.
fn card_facts(ext: &Value, ns: &str, merged: &Map<String, (String, Value)>) -> Vec<Value> {
    let fact = |field: &str, label: &Value, unit: &Value| {
        let (from, value) = merged.get(&format!("{ns}.{field}"))?;
        Some(
            json!({"field": field, "label": label.as_str().unwrap_or(field), "unit": unit,
                    "value": value, "from": from}),
        )
    };
    match ext["display"]["facts"].as_array() {
        Some(facts) => facts
            .iter()
            .filter_map(|f| match f.as_str() {
                Some(field) => fact(field, &Value::Null, &Value::Null),
                None => fact(f["field"].as_str()?, &f["label"], &f["unit"]),
            })
            .collect(),
        None => merged
            .keys()
            .filter_map(|k| k.strip_prefix(&format!("{ns}.")))
            .filter_map(|field| fact(field, &Value::Null, &Value::Null))
            .collect(),
    }
}

/// Namespaces in the viewing portal's order: its focus, then `namespaces.order`, then the rest;
/// `namespaces.hide` leaves some out.
fn ordered<'n>(names: Vec<&'n String>, display: &Value) -> Vec<&'n String> {
    let listed = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let hide = listed(&display["namespaces"]["hide"]);
    let mut first = listed(&display["namespaces"]["order"]);
    if let Some(focus) = display["focus"].as_str() {
        first.retain(|n| n != focus);
        first.insert(0, focus.to_owned());
    }
    let rank = |n: &String| first.iter().position(|f| f == n).unwrap_or(first.len());
    let mut out: Vec<&String> = names.into_iter().filter(|n| !hide.contains(n)).collect();
    out.sort_by_key(|n| (rank(n), n.as_str()));
    out
}

/// The next step on one scorecard, from a portal's definition and the entity's rule outcomes.
fn step(card: &Value, level: &str, outcomes: &Value) -> Option<Value> {
    let rules: Vec<Value> = card["rules"]
        .as_array()?
        .iter()
        .map(|r| json!({"name": r["name"], "level": r["level"], "check": "true"}))
        .collect();
    let sc: Scorecard = serde_json::from_value(json!({
        "name": card["name"], "kind": card["kind"], "owner": string_of(&card["owner"]),
        "levels": card["levels"], "rules": rules
    }))
    .ok()?;
    let outcomes: BTreeMap<String, String> =
        serde_json::from_value(outcomes.clone()).unwrap_or_default();
    let next = next_step(&sc, level, &outcomes);
    (next["state"] != "none").then_some(next)
}

/// Drop empty v2 keys, so a block that reads one is left out rather than drawn empty.
fn prune(view: &mut Value) {
    if let Some(o) = view.as_object_mut() {
        o.retain(|_, v| match v {
            Value::Null => false,
            Value::Array(a) => !a.is_empty(),
            Value::Object(m) => !m.is_empty(),
            _ => true,
        });
    }
}

/// The report the UI reads, gathered entity by entity.
#[derive(Default)]
struct Report {
    catalog: BTreeMap<String, Vec<String>>,
    entities: serde_json::Map<String, Value>,
    views: serde_json::Map<String, Value>,
    scorecards: serde_json::Map<String, Value>,
    scores: BTreeMap<String, serde_json::Map<String, Value>>,
}

impl Report {
    /// The report's key for a scorecard as one source defines it. The first definition seen
    /// keeps the scorecard's name; another version of it (other levels or rules) gets its own
    /// entry, `name@2`, `name@3` and so on, titled with its levels, so every level and rule
    /// outcome is read against the definition that produced it.
    fn definition(&mut self, card: &Value, term: &str) -> String {
        let name = string_of(&card["name"]);
        let rules: serde_json::Map<String, Value> = card["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                (
                    string_of(&r["name"]),
                    json!({"level": r["level"], "fix": r["fix"], "basis": "measured"}),
                )
            })
            .collect();
        let title = card["title"].as_str().unwrap_or(&name).to_owned();
        let mut definition = json!({"title": title, "kind": term, "levels": card["levels"],
                                    "owner": card["owner"], "role": "standard", "rules": rules});
        let same = |d: &Value| {
            ["kind", "levels", "rules"]
                .iter()
                .all(|k| d[*k] == definition[*k])
        };
        let variant = |k: &str| k == name || k.strip_prefix(&format!("{name}@")).is_some();
        if let Some((k, _)) = self.scorecards.iter().find(|(k, d)| variant(k) && same(d)) {
            return k.clone();
        }
        let n = self.scorecards.keys().filter(|k| variant(k)).count();
        let key = if n == 0 {
            name
        } else {
            format!("{name}@{}", n + 1)
        };
        if n > 0 {
            let levels: Vec<String> = card["levels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(string_of)
                .collect();
            definition["title"] = json!(format!("{title} ({})", levels.join(", ")));
        }
        self.scorecards.insert(key.clone(), definition);
        key
    }

    /// One entity's primary result on a scorecard, under the key `definition` gave it.
    fn add_score(&mut self, key: &str, id: &str, level: &str, outcomes: &Value) {
        self.scores
            .entry(key.to_owned())
            .or_default()
            .insert(id.to_owned(), json!({"level": level, "rules": outcomes}));
    }

    fn into_json(self, f: &Federated) -> Value {
        let p = f.portal_json(f.portal);
        let kinds: serde_json::Map<String, Value> = self
            .catalog
            .keys()
            .map(|k| (k.clone(), json!({"title": k, "fields": {}})))
            .collect();
        json!({
            // As a lone portal's report: `portal` is the title people read, `portalName` the key.
            "portal": p["title"].as_str().unwrap_or(f.portal), "portalName": f.portal,
            "catalog": self.catalog, "entities": self.entities, "kinds": kinds,
            "scorecards": self.scorecards, "scores": self.scores, "views": self.views,
            "pageTemplates": seikika_model::page::templates(),
        })
    }
}
