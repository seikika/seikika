use crate::{cli, read, yaml};
use seikika_expr::mutation::{Edit, generate};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct Case {
    pub cards: Vec<String>,
    pub rule: String,
    pub original: String,
    pub replacement: String,
    pub id: String,
    pub file: PathBuf,
    pub patch: String,
    pub probe: bool,
}

impl Case {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.cards.join("+"), self.rule, self.id)
    }
    pub fn package(&self) -> Option<&str> {
        self.file
            .strip_prefix("packages")
            .ok()?
            .iter()
            .next()?
            .to_str()
    }
}

fn sources(root: &Path) -> Vec<(PathBuf, Value)> {
    let mut dirs = vec![(PathBuf::from(".seikika/standards"), Value::Null)];
    let manifest = yaml(&root.join(".seikika/seikika.yaml"));
    for item in manifest["include"].as_array().unwrap() {
        if let Some(p) = item["package"].as_str() {
            dirs.push((
                Path::new(p.strip_prefix("../").unwrap()).join("fragments"),
                item["with"].clone(),
            ));
        }
    }
    let mut files = Vec::new();
    for (dir, params) in dirs {
        if !root.join(&dir).exists() {
            continue;
        }
        for file in fs::read_dir(root.join(&dir)).unwrap() {
            let name = dir.join(file.unwrap().file_name());
            if name.extension().is_some_and(|s| s == "yaml") {
                files.push((name, params.clone()));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn expanded(name: &str, params: &Value) -> String {
    let mut name = name.to_string();
    if let Some(map) = params.as_object() {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                name = name.replace(&format!("${{param:{k}}}"), s);
            }
        }
    }
    name
}

pub fn plan(root: &Path) -> Vec<Case> {
    let baseline = read(&root.join(".seikika/results.json"));
    let gold: BTreeSet<_> = baseline["results"]["meta-scorecard"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, s)| s["level"] == "gold")
        .filter_map(|(k, _)| k.strip_prefix("scorecard:seikika/"))
        .collect();
    let records = cli(root, &["describe", "portal", ".seikika"]);
    assert!(records.status.success());
    let mut rules = BTreeMap::new();
    for line in String::from_utf8(records.stdout).unwrap().lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        if row["kind"] == "rule" {
            let d = &row["data"];
            rules.insert(
                (
                    d["scorecard"].as_str().unwrap().to_owned(),
                    d["name"].as_str().unwrap().to_owned(),
                ),
                d.clone(),
            );
        }
    }
    let mut controls = BTreeSet::new();
    let mut cases = BTreeMap::new();
    for (file, params) in sources(root) {
        let doc = yaml(&root.join(&file));
        let Some(cards) = doc["scorecards"].as_array() else {
            continue;
        };
        for (ci, card) in cards.iter().enumerate() {
            let name = expanded(card["name"].as_str().unwrap(), &params);
            if !gold.contains(name.as_str()) {
                continue;
            }
            for (ri, rule) in card["rules"].as_array().unwrap().iter().enumerate() {
                let label = rule["name"].as_str().unwrap().to_string();
                let data = &rules[&(name.clone(), label.clone())];
                let pinned = ["pass", "fail"].iter().all(|v| {
                    data["testedOutcomes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|x| x == v)
                });
                let original = data["definition"]["check"].as_str().unwrap().trim();
                let source = rule["check"].as_str().unwrap().trim();
                let edits = generate(original)
                    .unwrap_or_else(|e| panic!("{name}/{label}: {original}: {e}"));
                for edit in edits {
                    let probe = edit.edit == Edit::Boundary && edit.id.starts_with("edge@root.");
                    if !probe && !edit.direct {
                        continue;
                    }
                    if edit.edit == Edit::Invert && !(pinned && controls.insert(name.clone())) {
                        continue;
                    }
                    // Invert the unresolved template, preserving each consumer's parameters.
                    let replacement = if edit.edit == Edit::Invert && source != original {
                        format!("!({source})")
                    } else {
                        edit.source
                    };
                    let entry = cases
                        .entry((file.clone(), ci, ri, edit.id.clone()))
                        .or_insert_with(|| {
                            let mut changed = doc.clone();
                            changed["scorecards"][ci]["rules"][ri]["check"] =
                                Value::String(replacement.clone());
                            let patch = serde_norway::to_string(&changed).unwrap();
                            assert_eq!(
                                serde_norway::from_str::<Value>(&patch).unwrap(),
                                changed,
                                "YAML round trip changed the document for {name}/{label}"
                            );
                            Case {
                                cards: vec![],
                                rule: label.clone(),
                                original: original.into(),
                                replacement: replacement.clone(),
                                id: edit.id,
                                file: file.clone(),
                                patch,
                                probe,
                            }
                        });
                    assert_eq!(entry.replacement, replacement);
                    assert_eq!(entry.original, original);
                    entry.cards.push(name.clone());
                }
            }
        }
    }
    assert_eq!(
        controls.iter().map(String::as_str).collect::<BTreeSet<_>>(),
        gold
    );
    let mut out: Vec<_> = cases.into_values().collect();
    out.sort_by_key(Case::key);
    let mut sampled = BTreeSet::new();
    out.retain(|c| !c.probe || sampled.insert(c.cards.clone()));
    out
}
