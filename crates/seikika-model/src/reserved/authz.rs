//! The tuples the core emits from the access kinds (docs/design/reserved-kinds.md §3.2): group
//! membership from `Group.members`, `parent` and `memberGroups`, and group ownership from
//! CODEOWNERS authority. Each is a tuple derivation like a portal's own, added only when the
//! portal's authorization model has the types and relations it writes, so a model without groups
//! gets none.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Each type in an OpenFGA model and, for each relation it defines, the words of its definition.
/// A line scan: enough to see which types and direct types exist, not a parser.
fn types(dsl: &str) -> Types {
    let mut out = Types::new();
    let mut current: Option<String> = None;
    for line in dsl.lines() {
        // `#` starts a comment at a line's start or after a space: `group#member` is a type.
        let line = line.split(" #").next().unwrap_or(line).trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("type ") {
            let name = name.trim().to_owned();
            out.entry(name.clone()).or_default();
            current = Some(name);
        } else if let (Some(def), Some(ty)) = (line.strip_prefix("define "), &current) {
            let Some((rel, rhs)) = def.split_once(':') else {
                continue;
            };
            out.entry(ty.clone()).or_default().insert(
                rel.trim().to_owned(),
                rhs.split(|c: char| "[], ()".contains(c))
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
        }
    }
    out
}

fn derivation(kind: &str, emit: String) -> Value {
    json!({"kind": kind, "emit": emit})
}

/// The core's tuple derivations for the document `o`, loaded from `root`. Reads the model file the
/// portal's `authz.model` names; none when there is no model or it can't be read.
pub fn tuples(root: &Path, o: &Map<String, Value>) -> Vec<Value> {
    let Some(model) = o
        .get("authz")
        .and_then(|a| a.get("model"))
        .and_then(Value::as_str)
    else {
        return Vec::new();
    };
    let Ok(dsl) = std::fs::read_to_string(root.join(model)) else {
        return Vec::new();
    };
    let types = types(&dsl);
    let mut out = membership(&types);
    out.extend(ownership(&types, o));
    out
}

type Types = BTreeMap<String, BTreeMap<String, BTreeSet<String>>>;

/// Whether `ty`'s relation `rel` lists `word` among its direct types.
fn direct(types: &Types, ty: &str, rel: &str, word: &str) -> bool {
    types
        .get(ty)
        .and_then(|t| t.get(rel))
        .is_some_and(|ws| ws.contains(word))
}

/// Group membership from `members`, `parent` and `memberGroups`.
fn membership(types: &Types) -> Vec<Value> {
    let direct = |ty: &str, rel: &str, word: &str| direct(types, ty, rel, word);
    let mut out = Vec::new();
    if types.contains_key("user") && direct("group", "member", "user") {
        out.push(derivation(
            "Group",
            "has(entity.members) ? entity.members.map(m, {'user': 'user:' + m, 'relation': \
             'member', 'object': entity.id}) : []"
                .into(),
        ));
    }
    if direct("group", "member", "group#member") {
        out.push(derivation(
            "Group",
            "has(entity.parent) ? [{'user': entity.id + '#member', 'relation': 'member', \
             'object': entity.parent}] : []"
                .into(),
        ));
        out.push(derivation(
            "Group",
            "has(entity.memberGroups) ? entity.memberGroups.map(g, {'user': g + '#member', \
             'relation': 'member', 'object': entity.id}) : []"
                .into(),
        ));
    }
    out
}

/// `group:<g> owner <entity>` from each CODEOWNERS authority field, for the types whose `owner`
/// takes a group.
fn ownership(types: &Types, o: &Map<String, Value>) -> Vec<Value> {
    let mut out = Vec::new();
    // Type names go into CEL text, so only plain identifiers are taken.
    let plain = |ty: &str| {
        ty.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    };
    let owned: Vec<&String> = types
        .iter()
        .filter(|(ty, _)| plain(ty) && direct(types, ty, "owner", "group"))
        .map(|(ty, _)| ty)
        .collect();
    if owned.is_empty() {
        return out;
    }
    let of_type = owned
        .iter()
        .map(|ty| format!("entity.id.startsWith('{ty}:')"))
        .collect::<Vec<_>>()
        .join(" || ");
    for k in o
        .get("kinds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(kind), Some(fields)) = (
            k.get("name").and_then(Value::as_str),
            k.get("fields").and_then(Value::as_object),
        ) else {
            continue;
        };
        for (field, spec) in fields {
            if spec.get("authority").is_some() {
                out.push(derivation(
                    kind,
                    format!(
                        "({of_type}) && entity.{field}.status in ['verified', 'inferred'] ? \
                         [{{'user': entity.{field}.owner, 'relation': 'owner', 'object': \
                         entity.id}}] : []"
                    ),
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "model\n  schema 1.1\n\ntype user\n\ntype group\n  relations\n    \
                         define member: [user, group#member]\n\ntype repository\n  relations\n    \
                         # who owns it\n    define owner: [group]\n    define can_view: member from owner\n";

    #[test]
    fn reads_types_and_direct_words() {
        let t = types(MODEL);
        assert!(t["group"]["member"].contains("group#member"));
        assert!(t["repository"]["owner"].contains("group"));
        assert!(t.contains_key("user"));
    }

    #[test]
    fn emits_only_what_the_model_has() {
        let dir = std::env::temp_dir().join(format!("seikika-authz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("model.fga"), MODEL).unwrap();
        let doc = json!({"authz": {"model": "model.fga", "tuples": []}, "kinds": [
            {"name": "Repository", "fields": {"ownership": {"type": "object", "authority": {}}}}]});
        let got = tuples(&dir, doc.as_object().unwrap());
        assert_eq!(got.len(), 4, "{got:?}");
        assert!(
            got[3]["emit"]
                .as_str()
                .unwrap()
                .contains("startsWith('repository:')")
        );
        // Interaction relations grant nothing until a model says so (D01M91JC11SHN4M9K4K4T60AV3Q).
        for interaction in [
            "collaboratesWith",
            "consumes",
            "facilitatedBy",
            "dottedLineTo",
            "reportsTo",
        ] {
            assert!(
                got.iter()
                    .all(|t| !t["emit"].as_str().unwrap().contains(interaction)),
                "{interaction} emitted a tuple: {got:?}"
            );
        }
        std::fs::write(dir.join("model.fga"), "model\n  schema 1.1\ntype user\n").unwrap();
        assert!(tuples(&dir, doc.as_object().unwrap()).is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
