//! Change as a protocol (docs/design/federation-evolution.md): a reorganization or a change to a
//! standard is a sequence of steps, each one an atomic edit of one or more manifests, and every
//! state in between is evaluated by the real pipeline ([`crate::evaluate`]).
//!
//! Two ways to make a change are compared:
//! - **naive**: the change as people usually make it (move a portal; edit a shared package in
//!   place);
//! - **planned**: the change as a protocol borrowed from consensus systems. A reorganization
//!   passes through a *joint* state, in which the new parent reads the portal while the old one
//!   still does (Raft's C_old,new), and then *commits* in one step that rewrites every path that
//!   named the old place. A change to a standard is published beside the old version, adopted
//!   one portal at a time (each owner accepting what it costs them), and the old version is
//!   retired last (expand, migrate, contract). Before every step the plan is checked, and it
//!   stops (blocked) rather than enter a state with a new error.
//!
//! What a state must satisfy is listed in [`INVARIANTS`].

use crate::scenario::{Package, Scenario};
use seikika_model::vocabulary::TermDecl;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The properties every state is checked for, by name, with what each means.
pub const INVARIANTS: &[(&str, &str)] = &[
    (
        "valid",
        "No error that the starting state didn't have: every portal validates, and no parent's composed view has an error finding",
    ),
    (
        "rooted",
        "Every portal that reported to a root still reaches one: nobody's results fall out of the federation",
    ),
    (
        "governed",
        "Every portal keeps some version of every standard it was held to",
    ),
    (
        "two-versions",
        "A change puts at most one more version of a standard in use than there was at the start",
    ),
    (
        "accepted",
        "Every drop in a level was accepted by the owner of the portal where it happened",
    ),
];

/// What someone wants changed.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Change {
    /// Move `portal` (and everything below it) under `to`.
    Reorg {
        /// The portal that moves.
        portal: String,
        /// Its new parent.
        to: String,
    },
    /// Change the package `package` by applying each patch in turn: one patch is a change made
    /// at once; two (add the new, then remove the old) are an expand and a contract. Patches are
    /// JSON pointers into the package's `manifest`, as [`crate::corpus::apply`] reads them.
    Evolve {
        /// The package key.
        package: String,
        /// Successive patches of its manifest.
        versions: Vec<Map<String, Value>>,
    },
}

/// One atomic edit of the organization's manifests.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "edit", rename_all = "kebab-case")]
pub enum Edit {
    /// Set a portal's parent.
    Parent {
        /// The portal that moves.
        portal: String,
        /// Its new parent.
        parent: String,
    },
    /// The parent stops reading `portal`, which is left without one.
    Orphan {
        /// The portal left without a parent.
        portal: String,
    },
    /// A second parent reads `portal` too: the joint state of a reorganization.
    Mirror {
        /// The portal read twice.
        portal: String,
        /// The second parent.
        parent: String,
    },
    /// The second parent's reading ends (it became the only one, or the move was abandoned).
    Unmirror {
        /// The portal whose second reading ends.
        portal: String,
    },
    /// `portal` declares `term` with an alias for a source it now composes: a declaration that
    /// moved with the subtree it is about, so the term keeps its meaning above.
    DeclareAlias {
        /// The portal that now declares the term.
        portal: String,
        /// The term.
        term: String,
        /// The source the alias is for, as a path from `portal`.
        source: String,
        /// The source's own name for the term.
        kind: String,
        /// The declaration it starts from, when `portal` doesn't declare the term yet.
        #[serde(skip)]
        decl: Box<TermDecl>,
    },
    /// A term declaration's alias at `portal` now names `to` (or is dropped, for `None`).
    TermAlias {
        /// The portal that declares the term.
        portal: String,
        /// The term.
        term: String,
        /// The source path the alias names now.
        from: String,
        /// The path it names after the edit.
        to: Option<String>,
    },
    /// A catalog alias at `portal` now names `to` (or is dropped).
    CatalogAlias {
        /// The portal whose catalog has the alias.
        portal: String,
        /// The source path the alias names now.
        from: String,
        /// The path it names after the edit.
        to: Option<String>,
    },
    /// Publish a new version of a package under `key`.
    Publish {
        /// The new version's package key.
        key: String,
        /// The new version.
        #[serde(skip)]
        package: Box<Package>,
    },
    /// Edit a package in place, for every portal that includes it at once.
    Replace {
        /// The package key edited.
        key: String,
        /// Its new content.
        #[serde(skip)]
        package: Box<Package>,
    },
    /// A portal moves from one version of a package to another, accepting what it costs.
    Adopt {
        /// The adopting portal.
        portal: String,
        /// The package key it includes now.
        from: String,
        /// The key it includes after.
        to: String,
    },
    /// Remove a package nobody includes any more.
    Retire {
        /// The package key removed.
        key: String,
    },
}

/// A group of edits made together, by the owners of the manifests they touch.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    /// What happens, in words.
    pub label: String,
    /// `move`, `joint`, `commit`, `publish`, `adopt`, `retire` or `in-place`.
    pub phase: String,
    /// The edits, applied together.
    pub edits: Vec<Edit>,
}

/// The steps for a change, and where a planned change had to stop.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    /// `naive` or `planned`.
    pub mode: String,
    /// The steps that run.
    pub steps: Vec<Step>,
    /// Why a planned change stopped before its next step, with the errors that step would add.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<Value>,
}

/// The suffix a portal mirrored under a second parent gets in the joint state.
const MIRROR: &str = "-joint";

/// A child's key under its new parent while it is still read by the old one.
pub fn mirror_key(portal: &str) -> String {
    format!("{portal}{MIRROR}")
}

/// Apply one edit. An edit that names nothing is an error, so a broken plan is never silent.
pub fn apply(s: &mut Scenario, edit: &Edit) -> Result<(), String> {
    let spec = |s: &mut Scenario, key: &str| {
        s.portals
            .get_mut(key)
            .ok_or_else(|| format!("no portal {key}"))
            .map(|_| ())
    };
    match edit {
        Edit::Parent { portal: p, parent } => {
            spec(s, parent)?;
            spec(s, p)?;
            s.portals.get_mut(p).expect("checked").parent = Some(parent.clone());
        }
        Edit::Orphan { portal: p } => {
            spec(s, p)?;
            s.portals.get_mut(p).expect("checked").parent = None;
        }
        Edit::Mirror { portal: p, parent } => mirror(s, p, parent)?,
        Edit::Unmirror { portal: p } => {
            for k in subtree(s, p) {
                s.portals
                    .remove(&mirror_key(&k))
                    .ok_or_else(|| format!("{k} is not read by a second parent"))?;
            }
        }
        Edit::TermAlias { .. } | Edit::CatalogAlias { .. } | Edit::DeclareAlias { .. } => {
            alias(s, edit)?
        }
        Edit::Publish { .. } | Edit::Replace { .. } | Edit::Adopt { .. } | Edit::Retire { .. } => {
            package(s, edit)?
        }
    }
    Ok(())
}

/// A second parent reads `p`'s whole subtree: the joint state. Paths are made of portal keys, and
/// the copies have their own, so a path inside the subtree names the copies (the scenario
/// model's stand-in for one portal read twice).
fn mirror(s: &mut Scenario, p: &str, parent: &str) -> Result<(), String> {
    for k in [p, parent] {
        if !s.portals.contains_key(k) {
            return Err(format!("no portal {k}"));
        }
    }
    let keys = subtree(s, p);
    let rename = |path: &str| -> String {
        path.split('/')
            .map(|seg| {
                if keys.iter().any(|k| k == seg) {
                    mirror_key(seg)
                } else {
                    seg.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("/")
    };
    for k in &keys {
        if s.portals.contains_key(&mirror_key(k)) {
            return Err(format!("{} already exists", mirror_key(k)));
        }
        let mut copy = s.portals[k].clone();
        copy.parent = Some(if k == p {
            parent.to_owned()
        } else {
            mirror_key(copy.parent.as_deref().unwrap_or_default())
        });
        for decl in copy.terms.values_mut() {
            decl.aliases = decl
                .aliases
                .iter()
                .map(|(src, kind)| (rename(src), kind.clone()))
                .collect();
        }
        for alias in &mut copy.aliases {
            alias.source = rename(&alias.source);
        }
        s.portals.insert(mirror_key(k), copy);
    }
    Ok(())
}

/// Publish, replace, adopt or retire a version of a package.
fn package(s: &mut Scenario, edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::Publish { key, .. } if s.packages.contains_key(key) => {
            return Err(format!("{key} is already published"));
        }
        Edit::Publish { key, package } | Edit::Replace { key, package } => {
            s.packages.insert(key.clone(), (**package).clone());
        }
        Edit::Adopt {
            portal: p,
            from,
            to,
        } => {
            let spec = s
                .portals
                .get_mut(p)
                .ok_or_else(|| format!("no portal {p}"))?;
            let at = spec
                .include
                .iter()
                .position(|i| i == from)
                .ok_or_else(|| format!("{p} does not include {from}"))?;
            spec.include[at] = to.clone();
        }
        Edit::Retire { key } => {
            if let Some((p, _)) = s.portals.iter().find(|(_, p)| p.include.contains(key)) {
                return Err(format!("{key} is still included by {p}"));
            }
            s.packages
                .remove(key)
                .ok_or_else(|| format!("no package {key}"))?;
        }
        _ => unreachable!("only package edits"),
    }
    Ok(())
}

fn alias(s: &mut Scenario, edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::TermAlias {
            portal,
            term,
            from,
            to,
        } => {
            let aliases = &mut s
                .portals
                .get_mut(portal)
                .and_then(|p| p.terms.get_mut(term))
                .ok_or_else(|| format!("no term {term} at {portal}"))?
                .aliases;
            let kind = aliases
                .remove(from)
                .ok_or_else(|| format!("no alias {from} for {term} at {portal}"))?;
            if let Some(to) = to {
                aliases.insert(to.clone(), kind);
            }
        }
        Edit::CatalogAlias { portal, from, to } => {
            let list = &mut s
                .portals
                .get_mut(portal)
                .ok_or_else(|| format!("no portal {portal}"))?
                .aliases;
            match to {
                Some(to) => list
                    .iter_mut()
                    .filter(|a| &a.source == from)
                    .for_each(|a| a.source = to.clone()),
                None => list.retain(|a| &a.source != from),
            }
        }
        Edit::DeclareAlias {
            portal,
            term,
            source,
            kind,
            decl,
        } => {
            let spec = s
                .portals
                .get_mut(portal)
                .ok_or_else(|| format!("no portal {portal}"))?;
            let entry = spec.terms.entry(term.clone()).or_insert_with(|| TermDecl {
                aliases: Default::default(),
                ..(**decl).clone()
            });
            entry.aliases.insert(source.clone(), kind.clone());
        }
        _ => unreachable!("only alias edits"),
    }
    Ok(())
}

/// `key` and every portal below it (mirrors left out).
fn subtree(s: &Scenario, key: &str) -> Vec<String> {
    s.portals
        .keys()
        .filter(|k| !k.ends_with(MIRROR) && ancestry(s, k).iter().any(|a| a == key))
        .cloned()
        .collect()
}

/// The portals from `key` up to its root, `key` first.
fn ancestry(s: &Scenario, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = Some(key.to_owned());
    while let Some(k) = at {
        if out.contains(&k) {
            break;
        }
        at = s.portals.get(&k).and_then(|p| p.parent.clone());
        out.push(k);
    }
    out
}

/// The source path from `ancestor` down to `key` (`a/b`), if `ancestor` is above it.
fn path(s: &Scenario, ancestor: &str, key: &str) -> Option<String> {
    let chain = ancestry(s, key);
    let at = chain.iter().position(|k| k == ancestor)?;
    (at > 0).then(|| {
        let mut below: Vec<&str> = chain[..at].iter().map(String::as_str).collect();
        below.reverse();
        below.join("/")
    })
}

/// The edits that keep every path naming the moved subtree pointed at it: a reference from a
/// portal that stays above its target is rewritten, and one from a portal the target leaves is
/// dropped (that portal no longer composes it). `after` is the organization once moved.
fn retarget(before: &Scenario, after: &Scenario, moved: &str, to: &str) -> Vec<Edit> {
    let subtree: BTreeSet<String> = before
        .portals
        .keys()
        .filter(|k| ancestry(before, k).iter().any(|a| a == moved))
        .cloned()
        .collect();
    let target = |holder: &str, source: &str| -> Option<String> {
        subtree
            .iter()
            .find(|k| path(before, holder, k).as_deref() == Some(source))
            .cloned()
    };
    let mut edits = Vec::new();
    for (holder, spec) in &before.portals {
        for (term, decl) in &spec.terms {
            for from in decl.aliases.keys() {
                if let Some(k) = target(holder, from) {
                    let now = path(after, holder, &k);
                    if now.as_deref() != Some(from) {
                        edits.push(Edit::TermAlias {
                            portal: holder.clone(),
                            term: term.clone(),
                            from: from.clone(),
                            to: now.clone(),
                        });
                    }
                    // The subtree left the portal that declared what its kind means: the
                    // declaration goes with it, to the new parent.
                    if let (None, Some(source)) = (now, path(after, to, &k)) {
                        edits.push(Edit::DeclareAlias {
                            portal: to.to_owned(),
                            term: term.clone(),
                            source,
                            kind: decl.aliases[from].clone(),
                            decl: Box::new(decl.clone()),
                        });
                    }
                }
            }
        }
        let sources: BTreeSet<&String> = spec.aliases.iter().map(|a| &a.source).collect();
        for from in sources {
            if let Some(k) = target(holder, from) {
                let to = path(after, holder, &k);
                if to.as_deref() != Some(from) {
                    edits.push(Edit::CatalogAlias {
                        portal: holder.clone(),
                        from: from.clone(),
                        to,
                    });
                }
            }
        }
    }
    edits
}

/// The steps for `change`, made the naive way or as a protocol. A planned change is checked
/// before each step, and stops at the first one that would add an error.
pub fn plan(s: &Scenario, change: &Change, planned: bool) -> Result<Plan, String> {
    startable(s)?;
    let steps = match (change, planned) {
        (Change::Reorg { portal, to }, false) => {
            let from = check_reorg(s, portal, to)?;
            vec![
                Step {
                    label: format!("{from} stops reading {portal}"),
                    phase: "drop".into(),
                    edits: vec![Edit::Orphan {
                        portal: portal.clone(),
                    }],
                },
                Step {
                    label: format!("{to} starts reading {portal}"),
                    phase: "pick-up".into(),
                    edits: vec![Edit::Parent {
                        portal: portal.clone(),
                        parent: to.clone(),
                    }],
                },
            ]
        }
        (Change::Reorg { portal, to }, true) => joint_reorg(s, portal, to)?,
        (Change::Evolve { package, versions }, false) => in_place(s, package, versions)?,
        (Change::Evolve { package, versions }, true) => rollout(s, package, versions)?,
    };
    let mode = if planned { "planned" } else { "naive" }.to_owned();
    if !planned {
        return Ok(Plan {
            mode,
            steps,
            blocked: None,
        });
    }
    let baseline = errors(&crate::evaluate(s));
    let mut state = s.clone();
    let mut kept = Vec::new();
    for step in steps {
        let mut next = state.clone();
        for e in &step.edits {
            apply(&mut next, e)?;
        }
        let added = new_errors(&baseline, &errors(&crate::evaluate(&next)));
        if !added.is_empty() {
            let blocked = json!({"before": step.label, "errors": added});
            return Ok(Plan {
                mode,
                steps: kept,
                blocked: Some(blocked),
            });
        }
        state = next;
        kept.push(step);
    }
    Ok(Plan {
        mode,
        steps: kept,
        blocked: None,
    })
}

fn check_reorg(s: &Scenario, portal: &str, to: &str) -> Result<String, String> {
    let from = s
        .portals
        .get(portal)
        .ok_or_else(|| format!("no portal {portal}"))?
        .parent
        .clone()
        .ok_or_else(|| format!("{portal} is a root; give it a parent instead"))?;
    if !s.portals.contains_key(to) {
        return Err(format!("no portal {to}"));
    }
    if ancestry(s, to).iter().any(|k| k == portal) {
        return Err(format!("{to} is below {portal}"));
    }
    if from == to {
        return Err(format!("{portal} is already under {to}"));
    }
    Ok(from)
}

/// Joint, then commit: the new parent reads the portal beside the old one; then, in one step,
/// the old parent lets go and every path naming the subtree is rewritten.
fn joint_reorg(s: &Scenario, portal: &str, to: &str) -> Result<Vec<Step>, String> {
    let from = check_reorg(s, portal, to)?;
    let mut moved = s.clone();
    apply(
        &mut moved,
        &Edit::Parent {
            portal: portal.into(),
            parent: to.into(),
        },
    )?;
    let mut commit = vec![
        Edit::Unmirror {
            portal: portal.into(),
        },
        Edit::Parent {
            portal: portal.into(),
            parent: to.into(),
        },
    ];
    commit.extend(retarget(s, &moved, portal, to));
    Ok(vec![
        Step {
            label: format!("{to} starts reading {portal}; {from} still does"),
            phase: "joint".into(),
            edits: vec![Edit::Mirror {
                portal: portal.into(),
                parent: to.into(),
            }],
        },
        Step {
            label: format!("{from} lets {portal} go, and every path to it is rewritten"),
            phase: "commit".into(),
            edits: commit,
        },
    ])
}

/// Each version of `key` after applying the patches in turn.
fn versions(
    s: &Scenario,
    key: &str,
    patches: &[Map<String, Value>],
) -> Result<Vec<Package>, String> {
    let base = s
        .packages
        .get(key)
        .ok_or_else(|| format!("no package {key}"))?;
    if patches.is_empty() {
        return Err("a change to a standard needs at least one patch".into());
    }
    let mut out = Vec::new();
    let mut doc = serde_json::to_value(base).map_err(|e| e.to_string())?;
    let rest = base.version.split_once('.').map_or("0.0", |(_, rest)| rest);
    let name = base.name.clone().unwrap_or_else(|| key.to_owned());
    // The next major after every version of this package, so a new version never reuses one.
    let mut major = s
        .packages
        .iter()
        .filter(|(k, p)| p.name.as_deref().unwrap_or(k) == name)
        .filter_map(|(_, p)| p.version.split('.').next()?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    for (i, patch) in patches.iter().enumerate() {
        let mut manifest = doc["manifest"].clone();
        patch_doc(&mut manifest, patch).map_err(|e| format!("patch {} of {key}: {e}", i + 1))?;
        doc["manifest"] = manifest;
        // The next major whose key no other package holds.
        let next = loop {
            major = major
                .checked_add(1)
                .ok_or_else(|| format!("{key} has no next major version"))?;
            if !s.packages.contains_key(&format!("{name}@{major}.{rest}")) {
                break major;
            }
        };
        doc["version"] = json!(format!("{next}.{rest}"));
        doc["name"] = json!(name);
        out.push(serde_json::from_value(doc.clone()).map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// [`crate::corpus::apply`]'s patch language, returning an error instead of panicking: each key is
/// a JSON pointer, a value sets it, `null` removes it, and `+<pointer>` appends to a list.
pub fn patch_doc(doc: &mut Value, patch: &Map<String, Value>) -> Result<(), String> {
    for (pointer, value) in patch {
        if let Some(list) = pointer.strip_prefix('+') {
            doc.pointer_mut(list)
                .and_then(Value::as_array_mut)
                .ok_or_else(|| format!("no list at {list}"))?
                .push(value.clone());
            continue;
        }
        let (parent, key) = pointer
            .rsplit_once('/')
            .ok_or_else(|| format!("{pointer} is not a pointer"))?;
        let key = key.replace("~1", "/").replace("~0", "~");
        match doc.pointer_mut(parent) {
            Some(Value::Object(map)) if value.is_null() => {
                map.remove(&key)
                    .ok_or_else(|| format!("nothing at {pointer}"))?;
            }
            Some(Value::Object(map)) => {
                map.insert(key, value.clone());
            }
            Some(Value::Array(items)) => {
                let i: usize = key
                    .parse()
                    .map_err(|_| format!("{pointer}: not an index"))?;
                if i >= items.len() {
                    return Err(format!("nothing at {pointer}"));
                }
                if value.is_null() {
                    items.remove(i);
                } else {
                    items[i] = value.clone();
                }
            }
            _ => return Err(format!("nothing at {parent}")),
        }
    }
    Ok(())
}

/// The portals that include `key`, in tree order.
fn adopters(s: &Scenario, key: &str) -> Vec<String> {
    crate::tree_order(s)
        .into_iter()
        .filter(|k| s.portals[k].include.iter().any(|i| i == key))
        .collect()
}

/// Edit the package in place: every portal that includes it changes at once.
fn in_place(s: &Scenario, key: &str, patches: &[Map<String, Value>]) -> Result<Vec<Step>, String> {
    Ok(versions(s, key, patches)?
        .into_iter()
        .map(|p| Step {
            label: format!(
                "{key} becomes {} in place, for {} portals at once",
                p.version,
                adopters(s, key).len()
            ),
            phase: "in-place".into(),
            edits: vec![Edit::Replace {
                key: key.into(),
                package: Box::new(p),
            }],
        })
        .collect())
}

/// Expand, migrate, contract: each version is published beside the last, adopted portal by
/// portal, and the last retired once nobody includes it.
fn rollout(s: &Scenario, key: &str, patches: &[Map<String, Value>]) -> Result<Vec<Step>, String> {
    let name = s
        .packages
        .get(key)
        .map_or(key, |p| p.name.as_deref().unwrap_or(key))
        .to_owned();
    let who = adopters(s, key);
    let mut steps = Vec::new();
    let mut current = key.to_owned();
    for p in versions(s, key, patches)? {
        let next = format!("{name}@{}", p.version);
        steps.push(Step {
            label: format!("publish {next} beside {current}"),
            phase: "publish".into(),
            edits: vec![Edit::Publish {
                key: next.clone(),
                package: Box::new(p),
            }],
        });
        for portal in &who {
            steps.push(Step {
                label: format!("{portal} adopts {next}, accepting what it changes"),
                phase: "adopt".into(),
                edits: vec![Edit::Adopt {
                    portal: portal.clone(),
                    from: current.clone(),
                    to: next.clone(),
                }],
            });
        }
        steps.push(Step {
            label: format!("retire {current}"),
            phase: "retire".into(),
            edits: vec![Edit::Retire {
                key: current.clone(),
            }],
        });
        current = next;
    }
    Ok(steps)
}

/// An error's identity: code, where, term (or path), and the portals it is about.
pub type ErrorKey = (String, String, String, String);

/// The errors in a result, by [`ErrorKey`], with a message for display. Messages name paths,
/// which a move changes, so an error's portals are its sources' own keys, not their paths: a
/// second conflict on one term, from another portal, is a new error.
pub fn errors(r: &Value) -> BTreeMap<ErrorKey, String> {
    let mut out = BTreeMap::new();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    for i in r["issues"].as_array().into_iter().flatten() {
        if i["severity"] == "error" {
            let key = (
                text(&i["code"]),
                String::new(),
                String::new(),
                String::new(),
            );
            out.insert(key, text(&i["message"]));
        }
    }
    for (k, p) in r["portals"].as_object().into_iter().flatten() {
        if p["valid"] == false {
            for d in p["diagnostics"].as_array().into_iter().flatten() {
                let key = (
                    text(&d["code"]),
                    base_key(k),
                    text(&d["path"]),
                    String::new(),
                );
                out.insert(key, text(&d["message"]));
            }
        }
    }
    for (k, v) in r["views"].as_object().into_iter().flatten() {
        for f in v["findings"].as_array().into_iter().flatten() {
            if f["severity"] == "error" {
                let mut who: Vec<String> = f["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|path| base_key(path.rsplit('/').next().unwrap_or(path)))
                    .collect();
                who.sort();
                who.dedup();
                let key = (
                    text(&f["code"]),
                    base_key(k),
                    text(&f["term"]),
                    who.join(","),
                );
                out.insert(key, text(&f["message"]));
            }
        }
    }
    out
}

/// A mirrored portal is the same portal, for comparing errors.
fn base_key(key: &str) -> String {
    key.strip_suffix(MIRROR).unwrap_or(key).to_owned()
}

/// Errors in `after` that `before` didn't have.
pub fn new_errors(
    before: &BTreeMap<ErrorKey, String>,
    after: &BTreeMap<ErrorKey, String>,
) -> Vec<Value> {
    // A conflict that loses a portal is the one already there, smaller; one that gains a
    // portal is new.
    let within = |small: &str, big: &str| {
        let big: BTreeSet<&str> = big.split(',').collect();
        small.split(',').all(|w| big.contains(w))
    };
    after
        .iter()
        .filter(|((code, at, term, who), _)| {
            !before
                .keys()
                .any(|(c, a, t, w)| (c, a, t) == (code, at, term) && within(who, w))
        })
        .map(|((code, at, term, _), message)| json!({"code": code, "at": at, "term": term, "message": message}))
        .collect()
}

/// Refuse an organization a change can't start from: one with structural errors (a parent that
/// names no portal, a cycle), or with a portal whose key a joint state would use.
fn startable(s: &Scenario) -> Result<(), String> {
    let broken: Vec<String> = crate::issues::structure(s)
        .into_iter()
        .filter(|i| i.severity == crate::issues::Severity::Error)
        .map(|i| i.message)
        .collect();
    if !broken.is_empty() {
        return Err(format!("fix the organization first: {}", broken.join("; ")));
    }
    if let Some(k) = s.portals.keys().find(|k| k.ends_with(MIRROR)) {
        return Err(format!(
            "{k} ends in {MIRROR}, which the simulator keeps for joint states"
        ));
    }
    Ok(())
}

/// Run a plan from `s`, evaluating every state with the real pipeline and checking each of
/// [`INVARIANTS`]. State 0 is the starting organization.
pub fn simulate(s: &Scenario, plan: &Plan) -> Result<Value, String> {
    startable(s)?;
    let first = crate::evaluate(s);
    let baseline = errors(&first);
    let start = Start::of(s);
    let mut state = s.clone();
    let mut previous = first.clone();
    let mut states = vec![snapshot(&start, &state, &first, &baseline, None, &previous)];
    for step in &plan.steps {
        for e in &step.edits {
            apply(&mut state, e)?;
        }
        let result = crate::evaluate(&state);
        states.push(snapshot(
            &start,
            &state,
            &result,
            &baseline,
            Some(step),
            &previous,
        ));
        previous = result;
    }
    let held = |name: &str| states.iter().all(|st| st["invariants"][name] == true);
    let invariants: Map<String, Value> = INVARIANTS
        .iter()
        .map(|(name, means)| {
            (
                (*name).to_owned(),
                json!({"held": held(name), "means": means}),
            )
        })
        .collect();
    Ok(json!({
        "mode": plan.mode, "blocked": plan.blocked, "states": states, "invariants": invariants,
        "ok": INVARIANTS.iter().all(|(name, _)| held(name)),
    }))
}

/// What the starting organization fixes: who reports to a root, and the standards each portal
/// is held to.
struct Start {
    rooted: BTreeSet<String>,
    standards: BTreeMap<String, BTreeSet<String>>,
    versions: BTreeMap<String, usize>,
}

impl Start {
    fn of(s: &Scenario) -> Start {
        let rooted = s
            .portals
            .keys()
            .filter(|k| s.portals[*k].parent.is_some())
            .cloned()
            .collect();
        let standards = s
            .portals
            .iter()
            .map(|(k, p)| (k.clone(), names(s, &p.include)))
            .collect();
        let versions = in_use(s).into_iter().map(|(k, v)| (k, v.len())).collect();
        Start {
            rooted,
            standards,
            versions,
        }
    }
}

/// The package names behind package keys (`ci@2` → `ci`).
fn names(s: &Scenario, keys: &[String]) -> BTreeSet<String> {
    keys.iter()
        .map(|k| {
            s.packages
                .get(k)
                .and_then(|p| p.name.clone())
                .unwrap_or_else(|| k.clone())
        })
        .collect()
}

/// The versions of each standard (by package name) that some portal includes.
fn in_use(s: &Scenario) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in s.portals.values() {
        for key in &p.include {
            if let Some(pkg) = s.packages.get(key) {
                let name = pkg.name.clone().unwrap_or_else(|| key.clone());
                out.entry(name).or_default().insert(pkg.version.clone());
            }
        }
    }
    out
}

/// One state: its portals as drawn, the errors it adds, and which invariants hold.
fn snapshot(
    start: &Start,
    s: &Scenario,
    result: &Value,
    baseline: &BTreeMap<ErrorKey, String>,
    step: Option<&Step>,
    previous: &Value,
) -> Value {
    let added = new_errors(baseline, &errors(result));
    let rooted = start.rooted.iter().all(|k| {
        let chain = ancestry(s, k);
        chain.len() > 1
            && chain
                .last()
                .and_then(|k| s.portals.get(k))
                .is_some_and(|p| p.parent.is_none())
    });
    let governed = start.standards.iter().all(|(k, want)| {
        s.portals
            .get(k)
            .is_some_and(|p| want.is_subset(&names(s, &p.include)))
    });
    let bounded = in_use(s)
        .iter()
        .all(|(name, v)| v.len() <= start.versions.get(name).copied().unwrap_or(0).max(1) + 1);
    let adopting: BTreeSet<&str> = step
        .into_iter()
        .flat_map(|st| &st.edits)
        .filter_map(|e| match e {
            Edit::Adopt { portal, .. } => Some(portal.as_str()),
            _ => None,
        })
        .collect();
    let drops = regressions(previous, result);
    let unaccepted: Vec<&Value> = drops
        .iter()
        .filter(|d| !d["portal"].as_str().is_some_and(|p| adopting.contains(p)))
        .collect();
    json!({
        "step": step, "valid": added.is_empty(), "errors": added,
        "regressions": drops, "portals": portals(s, result, &added),
        "invariants": {
            "valid": added.is_empty(), "rooted": rooted, "governed": governed,
            "two-versions": bounded,
            "accepted": unaccepted.is_empty(),
        },
    })
}

/// Each portal as the simulator draws it.
fn portals(s: &Scenario, result: &Value, added: &[Value]) -> Value {
    let order = crate::tree_order(s);
    let at: BTreeMap<&str, usize> = added.iter().fold(BTreeMap::new(), |mut m, e| {
        *m.entry(e["at"].as_str().unwrap_or_default()).or_default() += 1;
        m
    });
    let list: Vec<Value> = order
        .iter()
        .map(|k| {
            let p = &s.portals[k];
            let includes: Vec<Value> = p
                .include
                .iter()
                .map(|i| json!({"key": i, "version": s.packages.get(i).map(|x| &x.version)}))
                .collect();
            json!({
                "key": k, "portal": base_key(k), "mirror": k.ends_with(MIRROR), "parent": p.parent,
                "owner": p.owner, "includes": includes,
                "valid": result["portals"][k]["valid"] != false,
                "errors": at.get(base_key(k).as_str()).copied().unwrap_or(0),
            })
        })
        .collect();
    Value::Array(list)
}

/// Every entity whose level fell between two results, by portal and scorecard.
pub fn regressions(before: &Value, after: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for (k, p) in after["portals"].as_object().into_iter().flatten() {
        let rank = |portal: &Value, card: &str, level: &str| -> i64 {
            portal["scorecards"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["name"] == card)
                .and_then(|c| c["levels"].as_array())
                .and_then(|l| l.iter().position(|x| x == level))
                .map_or(-1, |i| i as i64)
        };
        let old = &before["portals"][base_key(k)];
        for (card, by) in p["scores"].as_object().into_iter().flatten() {
            for (entity, level) in by.as_object().into_iter().flatten() {
                let Some(was) = old["scores"][card][entity].as_str() else {
                    continue;
                };
                let now = level.as_str().unwrap_or_default();
                if rank(p, card, now) < rank(old, card, was) {
                    out.push(
                        json!({"portal": base_key(k), "scorecard": card, "entity": entity,
                                    "from": was, "to": now}),
                    );
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
