//! Reserved kinds (D01M91JBXQ58ZQ5ECCKPE4DJB9W, docs/design/reserved-kinds.md): the kinds the core
//! declares in every portal and whose shape it owns.
//!
//! [`inject`] adds their declarations, and the two connectors that feed them, to a loaded document
//! after the portal's own kinds, before kind extensions fold. So an extension can add namespaced
//! fields and relations to them (D01M91JBYV2Z4TGTJ6YQ1XVXJ61), and `seikika validate` reports a
//! portal kind that takes a reserved name as `reserved.redeclared`.

mod authz;
pub mod contract;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// The connector that feeds the portal's own model: `seikika describe portal` run on the portal.
pub const CONNECTOR: &str = "seikika";
/// The connector that reads the portal's assessment files.
pub const ASSESSMENTS: &str = "seikika-assessments";
/// The records [`CONNECTOR`] sends. `waiver` has no reserved kind: a package may catalog it.
pub const RECORDS: [&str; 11] = [
    "portal",
    "action",
    "scorecard",
    "rule",
    "kind",
    "field",
    "connector",
    "rubric",
    "track",
    "campaign",
    "waiver",
];

/// The connector that feeds `Language` and `Unit`: `seikika resolve --records` run on the
/// checkout (D01M9CRSW2S96VQCG91H9CDSGZN). Added only when the manifest has a `languages` section.
pub const LANGUAGES: &str = "seikika-languages";
/// The records [`LANGUAGES`] sends.
pub const LANGUAGE_RECORDS: [&str; 2] = ["language", "unit"];

/// The kinds [`LANGUAGES`] feeds.
pub const LANGUAGE_KINDS: [&str; 2] = ["Language", "Unit"];

/// The records [`ASSESSMENTS`] sends. `finding` has no reserved kind: one per fail or unsure
/// verdict, which a package may catalog (D01M92BWVJ8GY2QDM4CWQ0H5RMR).
pub const ASSESSMENT_RECORDS: [&str; 2] = ["assessment", "finding"];

const KINDS: &str = include_str!("../reserved/kinds.yaml");

/// What readers are told about a reserved kind beside its description, from its `docs` in
/// `reserved/kinds.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindDocs {
    /// The shape of its entities' ids, such as `scorecard:<portal>/<name>`.
    pub id: String,
    /// The question the kind's own section of a page answers (docs/design/reserved-kinds.md §5).
    pub question: String,
    /// Where its entities come from.
    pub source: String,
}

/// The shipped file: the declarations a manifest gets, and each kind's `docs`, which it does not.
fn shipped() -> &'static (Vec<Value>, BTreeMap<String, KindDocs>) {
    static SHIPPED: OnceLock<(Vec<Value>, BTreeMap<String, KindDocs>)> = OnceLock::new();
    SHIPPED.get_or_init(|| {
        let mut doc: Value = serde_norway::from_str(KINDS).expect("reserved/kinds.yaml parses");
        let mut docs = BTreeMap::new();
        for kind in doc["kinds"].as_array_mut().into_iter().flatten() {
            let words = kind.as_object_mut().and_then(|k| k.remove("docs"));
            let words = serde_json::from_value(words.unwrap_or_default())
                .expect("every kind in reserved/kinds.yaml has docs");
            docs.insert(kind["name"].as_str().unwrap_or_default().to_owned(), words);
        }
        (doc["kinds"].as_array().cloned().unwrap_or_default(), docs)
    })
}

/// The reserved kinds' declarations, as the core ships them.
pub fn declarations() -> &'static [Value] {
    &shipped().0
}

/// What readers are told about the reserved kind `name`.
pub fn docs(name: &str) -> Option<&'static KindDocs> {
    shipped().1.get(name)
}

/// The reserved kinds as `seikika describe reserved-kinds` prints them and the docs site shows them:
/// each declaration's words and shape, its [`KindDocs`], and `fedBy`, which is `portal` for a kind
/// the core always feeds, `languages` for one it feeds when the manifest has that section, and
/// `connectors` for one a portal binds its own connectors to.
pub fn reference() -> Vec<Value> {
    declarations()
        .iter()
        .filter_map(|kind| {
            let name = kind["name"].as_str()?;
            let words = docs(name)?;
            let fed_by = if BINDABLE.contains(&name) {
                "connectors"
            } else if LANGUAGE_KINDS.contains(&name) {
                "languages"
            } else {
                "portal"
            };
            Some(json!({
                "name": name, "description": kind["description"], "id": words.id,
                "question": words.question, "source": words.source, "fedBy": fed_by,
                "fields": kind["fields"],
                "relations": kind.get("relations").cloned().unwrap_or_else(|| json!({})),
            }))
        })
        .collect()
}

/// The reserved kinds' names, in declaration order.
pub fn names() -> impl Iterator<Item = &'static str> {
    declarations().iter().filter_map(|k| k["name"].as_str())
}

/// Whether `name` is a reserved kind's name.
pub fn is_reserved(name: &str) -> bool {
    names().any(|n| n == name)
}

/// The reserved kinds a portal binds its own connectors to; the core feeds the rest.
pub const BINDABLE: [&str; 2] = ["Group", "User"];

/// What a binding gets from the core's declaration.
const FILLED: [&str; 4] = ["fields", "title", "description", "relations"];

/// Whether `name` is a connector the core declares.
pub fn is_core_connector(name: &str) -> bool {
    name == CONNECTOR || name == ASSESSMENTS || name == LANGUAGES
}

/// `a/b/../c` → `a/c`, without touching the file system.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(out.components().next_back(), Some(Component::Normal(_))) =>
            {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// The portal's path as `seikika describe portal` takes it: its directory, or its manifest file
/// when that has another name.
pub(crate) fn portal_path(root: &Path, manifest_file: &str) -> PathBuf {
    if matches!(
        manifest_file,
        "seikika.yaml" | "seikika.yml" | "seikika.json"
    ) {
        normalize(root)
    } else {
        normalize(&root.join(manifest_file))
    }
}

/// The describer's argument vector: the portal, those it `describes`, and its committed results
/// where `seikika report --baseline` keeps them, which give each meta card's live outcomes.
fn describe_command(root: &Path, portal: &Path, o: &serde_json::Map<String, Value>) -> Vec<String> {
    let mut command = vec![
        "seikika".to_owned(),
        "describe".into(),
        "portal".into(),
        text(portal),
    ];
    let also = o.get("portal").and_then(|p| p.get("describes"));
    command.extend(
        also.and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|rel| text(&normalize(&root.join(rel)))),
    );
    let results = root.join("results.json");
    if portal == normalize(root) && results.is_file() {
        command.push("--results".into());
        command.push(format!("{}={}", text(portal), text(&normalize(&results))));
    }
    command
}

/// Where the portal's assessment files are: `assessments/` and each `assessmentDirectories` entry.
fn assessment_globs(root: &Path, o: &serde_json::Map<String, Value>) -> Vec<String> {
    let mut globs = vec![text(&normalize(&root.join("assessments/**/*.y*ml")))];
    let dirs = o.get("portal").and_then(|p| p.get("assessmentDirectories"));
    for dir in dirs
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|d| d.values())
        .filter_map(Value::as_str)
    {
        let glob = text(&normalize(&root.join(dir).join("**/*.y*ml")));
        if !globs.contains(&glob) {
            globs.push(glob);
        }
    }
    globs
}

/// The two connectors that feed the reserved kinds.
fn core_connectors(command: Vec<String>, assessments: Vec<String>, portal: &Path) -> Vec<Value> {
    let every = |v: Value| -> Value {
        RECORDS
            .iter()
            .map(|r| ((*r).to_owned(), v.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    vec![
        json!({
            "name": CONNECTOR, "package": "builtin:runner", "runtime": "in-image", "reserved": true,
            "config": {"name": CONNECTOR, "root": ".", "jobs": [
                {"name": "describe-portal", "command": command, "parse": "ndjson", "kinds": RECORDS}]},
            "records": RECORDS,
            "refresh": every(json!(["external_ids"])),
            "freshness": every(json!("5m")),
        }),
        json!({
            "name": ASSESSMENTS, "package": "builtin:assessments", "runtime": "in-image", "reserved": true,
            "config": {"root": ".",
                       "assessments": assessments, "assessmentManifest": text(portal)},
            "records": ASSESSMENT_RECORDS,
            "refresh": {"assessment": ["external_ids"], "finding": ["external_ids"]},
            "freshness": {"assessment": "5m", "finding": "5m"},
        }),
    ]
}

/// The connector that resolves the checkout into `language` and `unit` records.
fn languages_connector(portal: &Path) -> Value {
    json!({
        "name": LANGUAGES, "package": "builtin:runner", "runtime": "in-image", "reserved": true,
        "config": {"name": LANGUAGES, "root": ".", "jobs": [
            {"name": "resolve", "command": ["seikika", "resolve", "--records", "--portal", text(portal)],
             "parse": "ndjson", "kinds": LANGUAGE_RECORDS}]},
        "records": LANGUAGE_RECORDS,
        "refresh": {"language": ["external_ids"], "unit": ["external_ids"]},
        "freshness": {"language": "5m", "unit": "5m"},
    })
}

/// The connectors the core adds to the portal `o`. The portal's own declarations and the path it
/// is loaded by decide every part of them.
fn connectors(root: &Path, manifest_file: &str, o: &serde_json::Map<String, Value>) -> Vec<Value> {
    let portal = portal_path(root, manifest_file);
    let mut core = core_connectors(
        describe_command(root, &portal, o),
        assessment_globs(root, o),
        &portal,
    );
    if o.contains_key("languages") {
        core.push(languages_connector(&portal));
    }
    core
}

/// Take the core's own connectors out of `doc`. Only one that is exactly what the core adds goes,
/// so a connector that a portal declares under the same name stays.
pub(crate) fn remove_connectors(root: &Path, manifest_file: &str, doc: &mut Value) {
    let own = doc.as_object();
    let core = own.map_or_else(Vec::new, |o| connectors(root, manifest_file, o));
    let list = doc["connectors"].as_array().into_iter().flatten();
    let kept: Vec<Value> = list.filter(|c| !core.contains(c)).cloned().collect();
    doc["connectors"] = kept.into();
}

/// The core's kinds as this portal gets them. Without a `languages` section no connector feeds the
/// language kinds, so they keep only native values, as an unbound Group or User does.
fn own_kinds(fed_languages: bool) -> impl Iterator<Item = Value> {
    declarations().iter().map(move |k| {
        let mut k = k.clone();
        if !fed_languages && LANGUAGE_KINDS.contains(&k["name"].as_str().unwrap_or("")) {
            k["identityFrom"] = json!(["native"]);
            k["sources"] = json!({"default": ["native"]});
            k.as_object_mut().map(|o| o.remove("map"));
        }
        k
    })
}

/// Take the core's own kinds out of `doc`, and out of a kind that binds one what the core filled
/// in. A release may word or extend its kinds without the portal having changed.
pub(crate) fn remove_kinds(doc: &mut Value) {
    let core: Vec<Value> = own_kinds(doc.get("languages").is_some()).collect();
    if let Some(Value::Array(kinds)) = doc.get_mut("kinds") {
        kinds.retain(|k| !core.contains(k));
        for kind in kinds.iter_mut().filter(|k| k["reserved"] == true) {
            let decl = declarations().iter().find(|d| d["name"] == kind["name"]);
            if let (Some(decl), Some(entry)) = (decl, kind.as_object_mut()) {
                entry.retain(|key, v| !FILLED.contains(&key.as_str()) || decl.get(key) != Some(v));
                entry.remove("reserved");
            }
        }
    }
}

/// The kinds' descriptions in 0.19, where this release words them differently.
const DESCRIBED_IN_0_19: [(&str, &str); 9] = [
    (
        "Portal",
        "The root of one described portal's standards graph: how many nodes each family has, which families a scorecard or rubric covers, and what re-judging the portal costs.",
    ),
    (
        "Scorecard",
        "A set of rules that rates entities of one kind. Each entity here identifies its source portal and the scorecard declared there.",
    ),
    (
        "Rule",
        "A rule of one of those scorecards: what it is made of, its tests and its outcomes.",
    ),
    (
        "Kind",
        "An entity kind declared in one of the portal manifests selected for inspection. Its ID includes the source portal and the kind name.",
    ),
    (
        "Field",
        "A field of a kind in one of the described portals.",
    ),
    (
        "PortalConnector",
        "A connector one of the described portals declares.",
    ),
    (
        "Rubric",
        "A rubric one of the described portals declares, with how it has been used.",
    ),
    (
        "Track",
        "A long-running program in one of the described portals: the goal a group of scorecards and campaigns works toward.",
    ),
    (
        "Campaign",
        "A time-bound goal over existing scorecards in one of the described portals: who owns it, its track, its dates and milestones.",
    ),
];

/// Undo in `doc` what this release changed in the core's kinds since 0.19, whose policy digest
/// covered them. Remove this with the digest it serves, once no upgrade starts from 0.19.
pub(crate) fn as_in_0_19(doc: &mut Value) {
    let kinds = doc.get_mut("kinds").and_then(Value::as_array_mut);
    for kind in kinds.into_iter().flatten() {
        if kind["reserved"] != true {
            continue;
        }
        if let Some((_, was)) = DESCRIBED_IN_0_19
            .iter()
            .find(|(name, _)| kind["name"] == *name)
        {
            kind["description"] = json!(was);
        }
        if kind["name"] == "Group"
            && let Some(fields) = kind["fields"].as_object_mut()
        {
            for added in ["description", "email", "links"] {
                fields.remove(added);
            }
        }
        if kind["name"] == "User"
            && let Some(ids) = kind.pointer_mut("/fields/externalIds/description")
        {
            *ids =
                json!("Their ids elsewhere as `system:id`, such as `github:alice` or a SCIM id.");
        }
    }
}

/// Append the reserved kinds and their connectors to `doc`, the document loaded from `root` and
/// `manifest_file`. Paths are written as `root` was given, so the connectors resolve them from the
/// working directory the portal is loaded from, as `seikika report` and `serve` run them. The one
/// file-system read is whether the portal keeps a `results.json` for the describer. Returns where
/// each appended entry landed and its pointer among the core's own, so diagnostics name [`FILE`].
pub fn inject(root: &Path, manifest_file: &str, doc: &mut Value) -> Vec<(String, String)> {
    let Some(o) = doc.as_object_mut() else {
        return Vec::new();
    };
    let core = connectors(root, manifest_file, o);
    let bound = bind(o);
    let fed_languages = o.contains_key("languages");
    let core_tuples = authz::tuples(root, o);
    let mut added = Vec::new();
    for (i, j) in &bound {
        added.push((format!("/kinds/{i}/fields"), format!("/kinds/{j}/fields")));
    }
    let mut append = |key: &str, items: Vec<Value>| {
        if let Value::Array(list) = o.entry(key).or_insert_with(|| json!([])) {
            for (j, item) in items.into_iter().enumerate() {
                added.push((format!("/{key}/{}", list.len()), format!("/{key}/{j}")));
                list.push(item);
            }
        }
    };
    append("connectors", core);
    let unbound = own_kinds(fed_languages)
        .enumerate()
        .filter(|(j, _)| !bound.iter().any(|(_, b)| b == j))
        .map(|(_, k)| k)
        .collect();
    append("kinds", unbound);
    if !core_tuples.is_empty()
        && let Some(Value::Array(list)) = o.get_mut("authz").and_then(|a| a.get_mut("tuples"))
    {
        for (j, t) in core_tuples.into_iter().enumerate() {
            added.push((
                format!("/authz/tuples/{}", list.len()),
                format!("/tuples/{j}"),
            ));
            list.push(t);
        }
    }
    added
}

/// Fill each binding, a portal kind entry with a reserved name and no `fields`, from the core's
/// declaration: its fields, title, description and relations, and `reserved: true`. The entry
/// keeps its own identityFrom, sources and map. Returns (portal index, declaration index) for
/// each binding of a [`BINDABLE`] kind, whose declaration is then not appended again. A binding of
/// a core-fed kind is filled too, so the manifest still parses, and `validate` reports it as
/// `reserved.bound` because the declaration is appended beside it.
fn bind(o: &mut serde_json::Map<String, Value>) -> Vec<(usize, usize)> {
    let mut bound = Vec::new();
    let Some(Value::Array(kinds)) = o.get_mut("kinds") else {
        return bound;
    };
    for (i, k) in kinds.iter_mut().enumerate() {
        let Some(entry) = k.as_object_mut() else {
            continue;
        };
        if entry.contains_key("fields") {
            continue;
        }
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let Some((j, decl)) = declarations()
            .iter()
            .enumerate()
            .find(|(_, d)| d["name"] == name.as_str())
        else {
            continue;
        };
        for key in FILLED {
            if let Some(v) = decl.get(key) {
                entry.entry(key).or_insert_with(|| v.clone());
            }
        }
        entry.insert("reserved".into(), Value::Bool(true));
        if BINDABLE.contains(&name.as_str()) && !bound.iter().any(|(_, b)| *b == j) {
            bound.push((i, j));
        }
    }
    bound
}

/// The label diagnostics give the core's declarations, as an included file's would be.
pub const FILE: &str = "seikika:reserved/kinds.yaml";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_kinds_of_the_core_are_taken_out() {
        let mut none = json!({"portal": {}});
        remove_kinds(&mut none);
        assert_eq!(none, json!({"portal": {}}));
        // A kind that a later release stopped declaring is not the core's any more.
        let gone = json!({"kinds": [{"name": "Gone", "reserved": true}]});
        let mut kept = gone.clone();
        remove_kinds(&mut kept);
        assert_eq!(kept, gone);
    }

    #[test]
    fn declarations_parse_and_are_marked() {
        let names: Vec<_> = names().collect();
        assert_eq!(names.first(), Some(&"Portal"));
        assert!(names.contains(&"Scorecard") && names.contains(&"Assessment"));
        assert!(declarations().iter().all(|k| k["reserved"] == true));
    }

    #[test]
    fn inject_appends_the_core_and_resolves_paths() {
        let mut doc = json!({"portal": {"name": "p", "describes": ["../other"]},
                             "kinds": [{"name": "Service"}], "connectors": [{"name": "git"}]});
        let added = inject(Path::new("repo/.seikika"), "seikika.yaml", &mut doc);
        // The portal's own entries keep their pointers.
        assert_eq!(doc["kinds"][0]["name"], "Service");
        assert_eq!(doc["kinds"][1]["name"], "Portal");
        assert_eq!(doc["connectors"][1]["name"], CONNECTOR);
        assert_eq!(doc["connectors"][2]["name"], ASSESSMENTS);
        // Every portal's assessments are the assessments connector's (D01M94HAJTXVYWXFT058HMQYGA6).
        assert_eq!(doc["connectors"][2]["package"], "builtin:assessments");
        assert!(added.contains(&("/kinds/1".into(), "/kinds/0".into())));
        assert!(added.contains(&("/connectors/2".into(), "/connectors/1".into())));
        assert_eq!(
            doc["connectors"][1]["config"]["jobs"][0]["command"],
            json!([
                "seikika",
                "describe",
                "portal",
                "repo/.seikika",
                "repo/other"
            ])
        );
        assert_eq!(
            doc["connectors"][2]["config"]["assessments"],
            json!(["repo/.seikika/assessments/**/*.y*ml"])
        );
    }

    #[test]
    fn a_kinds_docs_match_its_ids_and_stay_out_of_the_manifest() {
        let mut doc = json!({"portal": {"name": "p"}});
        inject(Path::new("x"), "seikika.yaml", &mut doc);
        for kind in doc["kinds"].as_array().unwrap() {
            assert!(kind.get("docs").is_none(), "{kind}");
        }
        for kind in declarations() {
            let name = kind["name"].as_str().unwrap();
            let id = &docs(name).unwrap().id;
            // The mapping starts with the id's prefix as a CEL string: `'rule:' + …`.
            if let Some(cel) = kind.pointer("/map/0/id").and_then(Value::as_str) {
                let prefix = id.split('<').next().unwrap();
                assert!(
                    cel.starts_with(&format!("'{prefix}'")),
                    "{name}: {id}, {cel}"
                );
            }
        }
    }

    #[test]
    fn the_reference_says_who_feeds_each_kind() {
        let kinds = reference();
        let fed_by = |by: &str| -> Vec<&str> {
            let fed = kinds.iter().filter(|k| k["fedBy"] == by);
            fed.filter_map(|k| k["name"].as_str()).collect()
        };
        assert_eq!(kinds.len(), declarations().len());
        assert_eq!(fed_by("languages"), ["Language", "Unit"]);
        assert_eq!(fed_by("connectors"), ["Group", "User"]);
        let rule = kinds.iter().find(|k| k["name"] == "Rule").unwrap();
        assert_eq!(rule["relations"]["ruleOf"]["to"], "Scorecard");
        assert_eq!(rule["fields"]["level"]["type"], "string");
    }

    #[test]
    fn a_languages_section_adds_the_languages_connector() {
        let mut bare = json!({"portal": {"name": "p"}});
        inject(Path::new("x"), "seikika.yaml", &mut bare);
        assert!(
            bare["connectors"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["name"] != LANGUAGES)
        );
        let mut doc = json!({"portal": {"name": "p"}, "languages": {}});
        inject(Path::new("repo/.seikika"), "seikika.yaml", &mut doc);
        let c = &doc["connectors"][2];
        assert_eq!(c["name"], LANGUAGES);
        assert_eq!(
            c["config"]["jobs"][0]["command"],
            json!([
                "seikika",
                "resolve",
                "--records",
                "--portal",
                "repo/.seikika"
            ])
        );
        assert!(is_core_connector(LANGUAGES));
    }

    #[test]
    fn a_manifest_file_is_described_by_its_path() {
        let mut doc = json!({"portal": {"name": "p"}});
        inject(Path::new("examples/x"), "public.yaml", &mut doc);
        assert_eq!(
            doc["connectors"][0]["config"]["jobs"][0]["command"][3],
            "examples/x/public.yaml"
        );
    }
}
