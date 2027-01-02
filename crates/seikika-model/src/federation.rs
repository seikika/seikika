//! What `federation.children` and actions on a portal's own entity declare for the author
//! (docs/design/federated-actions.md §5.1). Loading a manifest fills them in, so `validate`, `run`,
//! `serve` and a parent reading this portal as a child all see the same manifest.
//!
//! - **`federation.children`** (a parent): the `federation` connector (builtin:federation), which
//!   keeps a clone of each child at its branch under the state directory; the `Portal` kind its
//!   `portal` records map to, keyed `portal:<key>`; `federation.portals: Portal`; and
//!   `runners.local.portals` listing the children, unless `runners.local` is declared.
//! - **An action on kind `Portal` in a portal that declares no `Portal` kind** (a repo portal):
//!   the `self` connector (builtin:runner, `repo` record of the portal's repository) and the
//!   `Portal` kind with one entity, `portal:<name>`, the portal itself.
//!
//! Whatever the author declares (a connector named `federation` or `self`, a `Portal` kind) is
//! left as it is.

use crate::manifest::ResolvedChild;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Wait for the only right to move the clone at `dir` to another commit, held until the returned
/// file is dropped. The connector that reads child portals and the runs that act in their clones
/// are separate processes and both fetch, check out and reset the same clone.
///
/// # Errors
/// When the lock file beside the clone cannot be opened or locked.
pub fn lock_clone(dir: &Path) -> std::io::Result<std::fs::File> {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.with_file_name(format!(".{name}.lock")))?;
    lock.lock()?;
    Ok(lock)
}

/// Where Seikika keeps local state: `SEIKIKA_STATE_DIR`, else `$XDG_STATE_HOME/seikika`, else
/// `~/.local/state/seikika`.
pub fn state_dir() -> PathBuf {
    std::env::var_os("SEIKIKA_STATE_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(|d| PathBuf::from(d).join("seikika")))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/seikika")))
        .unwrap_or_else(|| std::env::temp_dir().join("seikika"))
}

/// The connector `federation.children` declares.
pub const CONNECTOR: &str = "federation";

/// The kind child portals and a portal's own entity have when the author declares none.
pub const PORTAL_KIND: &str = "Portal";

/// A child's key when it names none: the URL's last segment, without `.git`.
pub fn default_key(git: &str) -> String {
    let last = git
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(git);
    last.strip_suffix(".git")
        .unwrap_or(last)
        .to_ascii_lowercase()
}

/// A path `git clone` would read as local, resolved against the manifest's directory; URLs
/// (`scheme://…`, `user@host:path`) are left as they are. The server resolves a child's git the
/// same way the connector does, so a relative path means the same to both.
pub fn clone_url(root: &Path, git: &str) -> String {
    let remote = git.contains("://") || git.split_once(':').is_some_and(|(h, _)| h.contains('@'));
    if remote {
        return git.to_owned();
    }
    let p = root.join(git);
    p.canonicalize()
        .unwrap_or_else(|_| lexical(&p))
        .display()
        .to_string()
}

fn lexical(p: &Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// FNV-1a, for a short stable directory name: two portals with one name in different checkouts
/// keep separate clones.
fn short_hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{:08x}", h >> 32)
}

/// The directory a parent keeps its children's clones in.
pub fn clones_dir(root: &Path, portal: &str) -> PathBuf {
    let abs = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let name: String = portal
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    state_dir()
        .join("federation")
        .join(format!("{name}-{}", short_hash(&abs.display().to_string())))
}

/// The directory the server keeps its OWN clone of a git child in, so a run can act in the child
/// without the server ever running git in the clone the connector writes. It is a sibling of
/// [`clones_dir`] under the state directory, so the confined federation connector — whose only
/// writable root is its clones directory — cannot reach it. One clone per parent, child key and
/// URL: two parents on one machine, and two children with one URL on different branches, keep
/// separate clones, so a preview and the run that follows it always see the same branch. The
/// readable prefix is the child's key; the hash over parent directory, key and URL keeps the rest
/// apart.
pub fn run_clone_dir(root: &Path, key: &str, url: &str) -> PathBuf {
    let parent = root
        .canonicalize()
        .unwrap_or_else(|_| root.to_path_buf())
        .display()
        .to_string();
    let name: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = if name.is_empty() {
        default_key(url)
    } else {
        name
    };
    state_dir().join("run-clones").join(format!(
        "{name}-{}",
        short_hash(&format!("{parent}\0{key}\0{url}"))
    ))
}

/// Take the clones' directory out of the children's connector, unless the portal chose its own.
pub(crate) fn remove_clones_dir(root: &Path, doc: &mut Value) {
    let portal = doc["portal"]["name"].as_str().unwrap_or_default();
    let ours = clones_dir(root, portal).display().to_string();
    for c in doc
        .get_mut("connectors")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter(|c| c["name"] == CONNECTOR && c["config"]["root"] == ours.as_str())
    {
        c["config"]["root"] = Value::Null;
    }
}

fn has_named(doc: &Value, list: &str, name: &str) -> bool {
    doc[list]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x["name"] == name))
}

fn push(doc: &mut Value, list: &str, item: Value) {
    let Some(o) = doc.as_object_mut() else {
        return;
    };
    if let Value::Array(a) = o.entry(list).or_insert_with(|| json!([])) {
        a.push(item);
    }
}

fn portal_kind(connector: &str, id: &str, set: &str) -> Value {
    json!({
        "name": PORTAL_KIND,
        "identityFrom": [format!("connector:{connector}")],
        "fields": {
            "name": {"type": "string"}, "key": {"type": "string"}, "title": {"type": "string"},
            "owner": {"type": "string"}, "path": {"type": "string"}, "dir": {"type": "string"},
            "actions": {"type": "list", "items": "object"}, "runner": {"type": "object"},
            "git": {"type": "object"}, "error": {"type": "string"}, "warning": {"type": "string"},
            "report": {"type": "object", "facet": "operator"},
            "reportError": {"type": "string", "facet": "operator"}
        },
        "sources": {"default": [format!("connector:{connector}")]},
        "map": [{"from": format!("{connector}/{}", if connector == "self" { "repo" } else { "portal" }),
                 "id": id, "set": set}]
    })
}

/// What a child's `git`, with its optional key and branch, means for the portal at `root`. The
/// connector's config and the server both use this, so they agree on every child.
pub(crate) fn resolved_child(
    root: &Path,
    git: &str,
    key: Option<&str>,
    branch: Option<&str>,
) -> ResolvedChild {
    ResolvedChild {
        key: key.map_or_else(|| default_key(git), str::to_owned),
        url: clone_url(root, git),
        branch: branch.unwrap_or("main").to_owned(),
    }
}

fn expand_children(root: &Path, doc: &mut Value) {
    let Some(children) = doc["federation"]["children"].as_array().cloned() else {
        return;
    };
    if children.is_empty() {
        return;
    }
    let portal = doc["portal"]["name"]
        .as_str()
        .unwrap_or("portal")
        .to_owned();
    let git: Vec<Value> = children
        .iter()
        .filter_map(|c| {
            let git = c["git"].as_str()?;
            Some(json!(resolved_child(
                root,
                git,
                c["key"].as_str(),
                c["branch"].as_str()
            )))
        })
        .collect();
    let keys: Vec<Value> = git.iter().map(|g| g["key"].clone()).collect();
    if !has_named(doc, "connectors", CONNECTOR) {
        push(
            doc,
            "connectors",
            json!({
                "name": CONNECTOR, "package": "builtin:federation", "runtime": "in-image",
                "config": {"root": clones_dir(root, &portal).display().to_string(),
                           "portals": ["*/.seikika/seikika.yaml"], "git": git},
                "records": ["portal"], "refresh": {"portal": ["external_ids"]},
                "freshness": {"portal": "5m"}
            }),
        );
    }
    let fed = &mut doc["federation"];
    if fed.get("portals").is_none_or(Value::is_null) {
        fed["portals"] = json!(PORTAL_KIND);
    }
    if fed["runners"]["local"].is_null() {
        if !fed["runners"].is_object() {
            fed["runners"] = json!({});
        }
        fed["runners"]["local"] = json!({"portals": keys});
    }
}

fn expand_self(root: &Path, doc: &mut Value) {
    let on_portal = doc["actions"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x["kind"] == PORTAL_KIND));
    if !on_portal || has_named(doc, "connectors", "self") {
        return;
    }
    let p = &doc["portal"];
    let name = p["name"].as_str().unwrap_or("portal").to_owned();
    let lit = |v: &Value| serde_json::to_string(v.as_str().unwrap_or("")).unwrap_or_default();
    let set = format!(
        "{{'name': {}, 'key': {}, 'title': {}, 'owner': {}}}",
        lit(&p["name"]),
        lit(&p["name"]),
        lit(if p["title"].is_string() {
            &p["title"]
        } else {
            &p["name"]
        }),
        lit(&p["owner"]),
    );
    let repo = if root.file_name().is_some_and(|n| n == ".seikika") {
        root.parent().unwrap_or(root)
    } else {
        root
    };
    let repo = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
    push(
        doc,
        "connectors",
        json!({
            "name": "self", "package": "builtin:runner", "runtime": "in-image",
            "config": {"localOnly":true,"jobs":[{"name":"repository","command":["seikika-facts","files","--json"],
                "parse":"ndjson","kinds":["repo"],"jsonArg":{"root":repo.display().to_string(),"repo":true}}]},
            "records": ["repo"], "refresh": {"repo": ["external_ids"]}, "freshness": {"repo": "5m"}
        }),
    );
    let id = serde_json::to_string(&format!("portal:{name}")).unwrap_or_default();
    feed_portal(doc, portal_kind("self", &id, &set));
}

/// Feed the `Portal` kind from a federation connector. The kind is reserved, so the core has
/// already declared it (D01M91JBXQ58ZQ5ECCKPE4DJB9W): add the connector's identity, sources, map
/// rule and any field it lacks. Without a declaration (a document not loaded from disk), add the
/// whole kind.
fn feed_portal(doc: &mut Value, kind: Value) {
    let Some(existing) = doc
        .get_mut("kinds")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.iter_mut().find(|k| k["name"] == PORTAL_KIND))
    else {
        push(doc, "kinds", kind);
        return;
    };
    let mut append = |key: &str, from: &Value| {
        if let (Some(into), Some(items)) = (
            existing.pointer_mut(key).and_then(Value::as_array_mut),
            from.pointer(key).and_then(Value::as_array),
        ) {
            for item in items {
                if !into.contains(item) {
                    into.push(item.clone());
                }
            }
        }
    };
    append("/identityFrom", &kind);
    append("/sources/default", &kind);
    append("/map", &kind);
    if let (Some(into), Some(fields)) = (
        existing["fields"].as_object_mut(),
        kind["fields"].as_object(),
    ) {
        for (name, field) in fields {
            into.entry(name.clone()).or_insert_with(|| field.clone());
        }
    }
}

/// What a child portal's `portal` record sets on its `Portal` entity. Only `key` is required: a
/// workspace sends every field, a remote inventory may send few.
const CHILD_SET: &str = "{'name': has(record.name) ? record.name : record.key, 'key': record.key, \
    'title': has(record.title) ? record.title : null, \
    'owner': has(record.owner) ? record.owner : null, \
    'path': has(record.path) ? record.path : null, 'dir': has(record.dir) ? record.dir : null, \
    'actions': has(record.actions) ? record.actions : [], \
    'runner': has(record.runner) ? record.runner : null, \
    'git': has(record.git) ? record.git : null, 'error': has(record.error) ? record.error : null, \
    'warning': has(record.warning) ? record.warning : null, \
    'report': has(record.report) ? record.report : null, \
    'reportError': has(record.reportError) ? record.reportError : null}";

/// Whether a kind or kind extension in `doc` maps `connector`'s `portal` records itself, by name.
/// A rule over every entry (`*/portal`, D01M96RQE7Z3Y49AQTJZNDGBAZ7) does not count: it can't say
/// which entries only add signals, and taking it for every entry would leave the discovering ones,
/// `federation.children` among them, with no rule that creates a Portal.
fn maps_portal_records(doc: &Value, connector: &str) -> bool {
    let from = format!("{connector}/portal");
    ["kinds", "kindExtensions"]
        .iter()
        .filter_map(|key| doc[*key].as_array())
        .flatten()
        .filter_map(|k| k["map"].as_array())
        .flatten()
        .any(|rule| rule["from"] == from.as_str())
}

/// Feed `Portal` from each connector that sends `portal` records: the workspace that
/// `federation.children` declares, one the author wrote, or a remote inventory. `Portal` is
/// reserved, so these feeds are the core's, not a binding (docs/design/reserved-kinds.md). A child
/// is identified by where it was found, not by the name it gives itself. A connector whose
/// `portal` records the manifest maps itself, such as a package's signals about the portal, adds
/// to entities it does not discover, so it is left to its own map.
fn expand_discovered(doc: &mut Value) {
    let discovering: Vec<String> = doc["connectors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["name"] != crate::reserved::CONNECTOR)
        .filter(|c| {
            !c["name"]
                .as_str()
                .is_some_and(|n| maps_portal_records(doc, n))
        })
        .filter(|c| {
            c["records"]
                .as_array()
                .is_some_and(|r| r.iter().any(|x| x == "portal"))
        })
        .filter_map(|c| c["name"].as_str().map(str::to_owned))
        .collect();
    for name in discovering {
        feed_portal(doc, portal_kind(&name, "'portal:' + record.key", CHILD_SET));
    }
}

/// Fill in what `federation.children` and actions on the portal's own entity declare.
pub fn expand(root: &Path, doc: &mut Value) {
    expand_children(root, doc);
    expand_discovered(doc);
    expand_self(root, doc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_at_a_time_may_move_a_clone() {
        let root = std::env::temp_dir().join(format!("lock-clone-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (clone, other) = (root.join("alpha"), root.join("beta"));
        let held = lock_clone(&clone).unwrap();
        drop(lock_clone(&other).unwrap());
        let file = std::fs::File::open(root.join(".alpha.lock")).unwrap();
        assert!(file.try_lock().is_err());
        drop(held);
        assert!(file.try_lock().is_ok());
        assert!(lock_clone(&root.join("missing/alpha")).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_servers_run_clone_is_outside_the_connectors_clones_territory() {
        // The confined federation connector may write only its clones directory (a child of
        // state/federation). The server's own run clone must sit outside that subtree, so the
        // connector can never plant git settings the server's git would read.
        let territory = state_dir().join("federation");
        let p = Path::new("/parent");
        let run = run_clone_dir(p, "web", "https://github.com/acme/web.git");
        assert!(
            !run.starts_with(&territory),
            "{} is inside the connector's territory {}",
            run.display(),
            territory.display()
        );
        assert!(run.starts_with(state_dir().join("run-clones")));
        // One clone per (parent, key, URL): two URLs sharing a last segment stay apart,
        let web = "https://github.com/acme/web.git";
        assert_ne!(
            run_clone_dir(p, "web", web),
            run_clone_dir(p, "web", "https://gitlab.com/other/web.git")
        );
        // two parents on one machine do not share a child's clone,
        assert_ne!(
            run_clone_dir(Path::new("/a"), "web", web),
            run_clone_dir(Path::new("/b"), "web", web)
        );
        // and two children of one parent with the same URL and different keys stay apart.
        assert_ne!(
            run_clone_dir(p, "web", web),
            run_clone_dir(p, "web-fork", web)
        );
    }

    #[test]
    fn keys_come_from_the_url() {
        assert_eq!(default_key("../repos/alpha.git"), "alpha");
        assert_eq!(
            default_key("https://github.com/acme/Pay-Svc.git/"),
            "pay-svc"
        );
        assert_eq!(default_key("git@github.com:acme/web"), "web");
    }

    #[test]
    fn children_declare_a_connector_a_kind_and_the_local_runner() {
        let root = Path::new("/org");
        let mut doc = json!({"portal": {"name": "org", "owner": "group:p"},
            "federation": {"children": [{"git": "../repos/alpha.git"},
                                        {"git": "https://x/acme/beta.git", "branch": "trunk", "key": "b"}]}});
        expand(root, &mut doc);
        let c = &doc["connectors"][0];
        assert_eq!(c["name"], "federation");
        // Child portals are the federation connector's (D01M94HAJTXVYWXFT058HMQYGA6).
        assert_eq!(c["package"], "builtin:federation");
        assert_eq!(
            c["config"]["git"][0],
            json!({"key": "alpha", "url": "/repos/alpha.git", "branch": "main"})
        );
        assert_eq!(c["config"]["git"][1]["url"], "https://x/acme/beta.git");
        assert_eq!(c["config"]["git"][1]["branch"], "trunk");
        assert_eq!(doc["kinds"][0]["name"], "Portal");
        assert_eq!(doc["federation"]["portals"], "Portal");
        assert_eq!(
            doc["federation"]["runners"]["local"]["portals"],
            json!(["alpha", "b"])
        );
        // The loaded document is validated again where it is copied, such as in an input bundle.
        assert_eq!(doc["federation"]["resolvedChildren"], Value::Null);
    }

    #[test]
    fn what_the_author_declares_wins() {
        let mut doc = json!({"portal": {"name": "org", "owner": "group:p"},
            "kinds": [{"name": "Portal"}],
            "federation": {"portals": "Portal", "children": [{"git": "/o/a.git"}],
                           "runners": {"local": {"portals": []}}}});
        expand(Path::new("/org"), &mut doc);
        assert_eq!(doc["kinds"].as_array().unwrap().len(), 1);
        assert_eq!(doc["federation"]["runners"]["local"]["portals"], json!([]));
    }

    #[test]
    fn portal_records_a_package_maps_itself_discover_nothing() {
        let mut doc = json!({"portal": {"name": "org", "owner": "group:p"},
            "kinds": [{"name": "Portal", "map": []}],
            "connectors": [{"name": "inventory", "records": ["portal"]},
                           {"name": "meta-signals", "records": ["portal"]}],
            "kindExtensions": [{"kind": "Portal", "namespace": "meta",
                                "map": [{"from": "meta-signals/portal"}]}]});
        expand(Path::new("/org"), &mut doc);
        let froms: Vec<_> = doc["kinds"][0]["map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["from"].clone())
            .collect();
        assert_eq!(froms, [json!("inventory/portal")]);
    }

    #[test]
    fn a_rule_over_every_entry_leaves_discovery_in_place() {
        let mut doc = json!({"portal": {"name": "org", "owner": "group:p"},
            "kinds": [{"name": "Portal", "map": []}],
            "connectors": [{"name": "eu", "records": ["portal"]},
                           {"name": "us", "records": ["portal"]}],
            "kindExtensions": [{"kind": "Portal", "namespace": "meta",
                                "map": [{"from": "*/portal"}]}]});
        expand(Path::new("/org"), &mut doc);
        let froms: Vec<_> = doc["kinds"][0]["map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["from"].clone())
            .collect();
        assert_eq!(froms, [json!("eu/portal"), json!("us/portal")]);
    }

    #[test]
    fn an_action_on_portal_is_on_the_portal_itself() {
        let mut doc = json!({"portal": {"name": "alpha", "owner": "group:m"},
            "actions": [{"name": "x", "kind": "Portal"}]});
        expand(Path::new("/r/alpha/.seikika"), &mut doc);
        let measurement = &doc["connectors"][0]["config"]["jobs"][0];
        assert_eq!(measurement["jsonArg"]["root"], "/r/alpha");
        assert_eq!(measurement["command"][0], "seikika-facts");
        assert_eq!(measurement["jsonArg"]["repo"], true);
        assert_eq!(doc["kinds"][0]["map"][0]["id"], "\"portal:alpha\"");
        assert_eq!(doc["kinds"][0]["map"][0]["from"], "self/repo");
        let mut doc = json!({"portal": {"name": "alpha", "owner": "group:m"},
            "actions": [{"name": "x", "kind": "Repository"}]});
        expand(Path::new("/r"), &mut doc);
        assert!(doc.get("connectors").is_none());
    }
}
