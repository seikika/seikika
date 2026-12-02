//! N full-stack squads (docs/design/enterprise-federation.md §5): every organization structure
//! names one full-stack squad, and the harness can run the structure with N copies of it.
//!
//! A copy renames everything the squad's `token` names: the team, the portals it owns (and their
//! scopes and fixtures), and the world records that mention it. `checkout` becomes
//! `sq2-checkout`, so `service:shop/checkout-web` becomes `service:shop/sq2-checkout-web`. Package
//! keys, terms and manifest fragments are shared, as they would be when another squad adopts the
//! same standards.
//!
//! A scenario's own assertions describe it at one squad. At N squads the harness checks
//! invariants that must hold for any N instead (`checks`).

use crate::scenario::{PortalSpec, Scenario};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The most copies the harness makes, so a playground edit can't exhaust the browser.
pub const MAX: usize = 500;

/// `squads:` in a scenario.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Squads {
    /// Team id of the full-stack squad to copy.
    pub template: String,
    /// The string that names the squad's things: its services, records and scopes.
    pub token: String,
    /// Entity ids the squad owns, one per layer, as the parent's federated view lists them.
    pub stack: Vec<String>,
    /// How many squads to run; the scenario's assertions are written for one.
    #[serde(default = "one")]
    pub count: usize,
}

fn one() -> usize {
    1
}

/// The name of copy `i` (2, 3, …) of `name`: the token prefixed, else the whole name.
pub fn copy_name(name: &str, token: &str, i: usize) -> String {
    if name.contains(token) {
        name.replace(token, &format!("sq{i}-{token}"))
    } else {
        format!("sq{i}-{name}")
    }
}

fn rename(v: &Value, token: &str, i: usize) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(token, &format!("sq{i}-{token}"))),
        Value::Array(a) => Value::Array(a.iter().map(|x| rename(x, token, i)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), rename(x, token, i)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The scenario with `n` squads: the template and `n - 1` copies.
pub fn scale(s: &Scenario, n: usize) -> Scenario {
    let mut out = s.clone();
    let Some(sq) = &s.squads else { return out };
    let n = n.clamp(1, MAX);
    if let Some(squads) = out.squads.as_mut() {
        squads.count = 1;
    }
    let owned: BTreeSet<&String> = s
        .portals
        .iter()
        .filter(|(_, p)| p.owner == sq.template)
        .map(|(k, _)| k)
        .collect();
    for i in 2..=n {
        if let Some(t) = s.teams.iter().find(|t| t.id == sq.template) {
            let mut t = t.clone();
            t.id = copy_name(&t.id, &sq.token, i);
            t.title = format!("{} {i}", t.title);
            out.teams.push(t);
        }
        for key in &owned {
            let p = &s.portals[*key];
            let copy = PortalSpec {
                owner: copy_name(&sq.template, &sq.token, i),
                title: p.title.as_ref().map(|t| format!("{t} {i}")),
                parent: p.parent.as_ref().map(|parent| {
                    if owned.contains(parent) {
                        copy_name(parent, &sq.token, i)
                    } else {
                        parent.clone()
                    }
                }),
                scope: p
                    .scope
                    .iter()
                    .map(|(c, e)| {
                        (
                            c.clone(),
                            e.replace(&sq.token, &format!("sq{i}-{}", sq.token)),
                        )
                    })
                    .collect(),
                fixtures: p
                    .fixtures
                    .iter()
                    .map(|(k, list)| {
                        (
                            k.clone(),
                            list.iter().map(|r| rename(r, &sq.token, i)).collect(),
                        )
                    })
                    .collect(),
                ..p.clone()
            };
            out.portals.insert(copy_name(key, &sq.token, i), copy);
        }
        for (from, list) in &s.world {
            let copies: Vec<Value> = list
                .iter()
                .filter(|r| r.to_string().contains(&sq.token))
                .map(|r| rename(r, &sq.token, i))
                .collect();
            out.world.entry(from.clone()).or_default().extend(copies);
        }
    }
    out
}

fn check(name: &str, failures: Vec<String>) -> Value {
    let passed = failures.is_empty();
    let mut a = json!({"name": name, "expect": "holds for any number of squads", "passed": passed});
    if !passed {
        let shown: Vec<String> = failures.iter().take(5).cloned().collect();
        a["error"] = format!("{} ({} in all)", shown.join("; "), failures.len()).into();
    }
    a
}

/// The template's portal or entity name for a name in the scaled result.
fn template_of(name: &str, token: &str, n: usize) -> String {
    (2..=n).fold(name.to_owned(), |s, i| {
        s.replace(&format!("sq{i}-{token}"), token)
    })
}

fn findings(view: &Value) -> BTreeSet<String> {
    view["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| format!("{} {} {}", f["severity"], f["code"], f["term"]))
        .collect()
}

/// Both results and the squad, as each invariant needs them.
struct Run<'a> {
    base: &'a Value,
    scaled: &'a Value,
    sq: &'a Squads,
    n: usize,
}

type Portals = serde_json::Map<String, Value>;

impl Run<'_> {
    fn token(&self) -> &str {
        &self.sq.token
    }
    fn portals(&self, v: &Value) -> Portals {
        v["portals"].as_object().cloned().unwrap_or_default()
    }
    fn template(&self, name: &str) -> String {
        template_of(name, self.token(), self.n)
    }
}

/// Whether any catalog in `view` lists `id`.
fn lists(view: &Value, id: &str) -> bool {
    view["catalog"]
        .as_object()
        .into_iter()
        .flatten()
        .any(|(_, c)| c.get(id).is_some())
}

/// Catalog size per term in a view.
fn sizes(v: &Value) -> BTreeMap<String, usize> {
    v["catalog"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(t, ids)| (t.clone(), ids.as_object().map_or(0, serde_json::Map::len)))
        .collect()
}

/// Invariants of a structure run with `n` squads, as assertions: `base` is the result with one.
pub fn checks(base: &Value, scaled: &Value, sq: &Squads, n: usize) -> Vec<Value> {
    let r = Run {
        base,
        scaled,
        sq,
        n,
    };
    vec![
        check(
            &format!("{} is a full-stack squad", sq.template),
            full_stack(&r),
        ),
        check(
            &format!("each of {n} squads' portals validates like the template's"),
            validity(&r),
        ),
        check("adding squads changes no existing score", unchanged(&r)),
        check(
            "every squad's services score like the template's",
            copies_score_alike(&r),
        ),
        check(
            "no new vocabulary findings: copies of one squad never collide",
            same_findings(&r),
        ),
        check(
            "every federated view lists each squad's full stack, and grows by exactly one squad per squad",
            growth(&r),
        ),
    ]
}

fn full_stack(r: &Run) -> Vec<String> {
    let mut f = Vec::new();
    if r.base["teams"].get(&r.sq.template).is_none() {
        f.push(format!("no team {}", r.sq.template));
    }
    for id in &r.sq.stack {
        if !r.base["views"]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(_, v)| lists(v, id))
        {
            f.push(format!("stack entity {id} is in no federated view"));
        }
        if !id.contains(r.token()) {
            f.push(format!(
                "stack entity {id} doesn't contain the token {}",
                r.token()
            ));
        }
    }
    if r.sq.stack.len() < 2 {
        f.push("a full-stack squad owns at least two layers".into());
    }
    f
}

fn validity(r: &Run) -> Vec<String> {
    let base = r.portals(r.base);
    r.portals(r.scaled)
        .iter()
        .filter_map(|(key, p)| {
            let t = r.template(key);
            let tp = base.get(&t)?;
            (tp["valid"] != p["valid"])
                .then(|| format!("{key} valid={} but {t} valid={}", p["valid"], tp["valid"]))
        })
        .collect()
}

fn unchanged(r: &Run) -> Vec<String> {
    let scaled = r.portals(r.scaled);
    let mut f = Vec::new();
    for (key, bp) in r.portals(r.base) {
        for (card, by) in bp["scores"].as_object().into_iter().flatten() {
            for (id, level) in by.as_object().into_iter().flatten() {
                let now = scaled
                    .get(&key)
                    .map_or(Value::Null, |p| p["scores"][card][id].clone());
                if now != *level {
                    f.push(format!("{key} {card} {id}: {level} became {now}"));
                }
            }
        }
    }
    f
}

fn copies_score_alike(r: &Run) -> Vec<String> {
    let base = r.portals(r.base);
    let mut f = Vec::new();
    for (key, p) in r.portals(r.scaled) {
        let tkey = r.template(&key);
        for (card, by) in p["scores"].as_object().into_iter().flatten() {
            for (id, level) in by.as_object().into_iter().flatten() {
                let tid = r.template(id);
                let want = base
                    .get(&tkey)
                    .map_or(Value::Null, |p| p["scores"][card][&tid].clone());
                if tid != *id && !want.is_null() && want != *level {
                    f.push(format!(
                        "{key} {card} {id}: {level}, template {tid}: {want}"
                    ));
                }
            }
        }
    }
    f
}

fn same_findings(r: &Run) -> Vec<String> {
    let mut f = Vec::new();
    for (key, v) in r.scaled["views"].as_object().into_iter().flatten() {
        let Some(bv) = r.base["views"].get(r.template(key)) else {
            continue;
        };
        let (now, was) = (findings(v), findings(bv));
        if now != was {
            let added: Vec<_> = now.difference(&was).cloned().collect();
            let lost: Vec<_> = was.difference(&now).cloned().collect();
            f.push(format!("{key}: new {added:?}, gone {lost:?}"));
        }
    }
    f
}

/// A view of a portal the squad runs is the squad's own: each copy has one like it. Every other
/// view that lists the squad grows by one squad per copy, and lists each copy's full stack.
fn growth(r: &Run) -> Vec<String> {
    let base_portals = r.portals(r.base);
    let owned: BTreeSet<&String> = base_portals
        .iter()
        .filter(|(_, p)| p["team"] == r.sq.template.as_str())
        .map(|(k, _)| k)
        .collect();
    let empty = serde_json::Map::new();
    let views = r.scaled["views"].as_object().unwrap_or(&empty);
    let mut f = Vec::new();
    for (key, v) in views {
        let t = r.template(key);
        if t != *key
            && owned.contains(&t)
            && let Some(bv) = r.base["views"].get(&t)
            && sizes(v) != sizes(bv)
        {
            f.push(format!(
                "{key}: {:?}, template {t}: {:?}",
                sizes(v),
                sizes(bv)
            ));
        }
    }
    for (key, bv) in r.base["views"].as_object().into_iter().flatten() {
        let Some(v) = views.get(key) else { continue };
        if owned.contains(key) {
            if sizes(v) != sizes(bv) {
                f.push(format!("{key}: the template's own view changed"));
            }
            continue;
        }
        f.extend(grows_by_squads(r, key, bv, v));
    }
    f
}

fn grows_by_squads(r: &Run, key: &str, bv: &Value, v: &Value) -> Vec<String> {
    let mut f = Vec::new();
    for (term, ids) in bv["catalog"].as_object().into_iter().flatten() {
        let squad = ids
            .as_object()
            .map_or(0, |o| o.keys().filter(|id| id.contains(r.token())).count());
        let want = ids.as_object().map_or(0, serde_json::Map::len) + (r.n - 1) * squad;
        let have = v["catalog"][term.as_str()]
            .as_object()
            .map_or(0, serde_json::Map::len);
        if want != have {
            f.push(format!("{key} {term}: {have} entities, expected {want}"));
        }
    }
    for id in r.sq.stack.iter().filter(|id| lists(bv, id)) {
        for i in 2..=r.n {
            let copy = copy_name(id, r.token(), i);
            if !lists(v, &copy) {
                f.push(format!("{key}: no {copy}"));
            }
        }
    }
    f
}
