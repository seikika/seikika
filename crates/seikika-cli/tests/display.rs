//! `seikika display show`: a kind's display keys, and the page they resolve to with the file that
//! set each key (entity-pages.md §6).

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The reference portal, with page keys on the Repository kind.
fn portal() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let reference =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    copy_dir(&reference, dir.path());
    let path = dir.path().join("seikika.yaml");
    let mut doc: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let kinds = doc["kinds"].as_array_mut().unwrap();
    let repo = kinds
        .iter_mut()
        .find(|k| k["name"] == "Repository")
        .unwrap();
    repo["display"] = json!({
        "questions": {"what": "What does this repository hold?"},
        "relations": {"^installedOn": "Apps installed"},
        "hide": ["act"],
    });
    std::fs::write(&path, serde_norway::to_string(&doc).unwrap()).unwrap();
    dir
}

fn show(portal: &Path, args: &[&str]) -> Output {
    let invocation = "seikika display show";
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(invocation.split_whitespace().skip(1))
        .args(args)
        .arg("--portal")
        .arg(portal)
        .output()
        .unwrap()
}

#[test]
fn resolved_marks_each_key_with_the_file_that_set_it() {
    let dir = portal();
    let out = show(dir.path(), &["Repository", "--resolved", "-o", "json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["page"]["template"], "guide");
    assert_eq!(
        v["page"]["sections"][0]["question"],
        "What does this repository hold?"
    );
    let from = v["setBy"]["/sections/0/question"].as_str().unwrap();
    assert!(
        from.starts_with("seikika.yaml#/kinds/") && from.ends_with("/display/questions/what"),
        "{from}"
    );
    assert_eq!(v["hidden"][0]["id"], "act");
    let ids: Vec<&str> = v["page"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert!(!ids.contains(&"act"), "{ids:?}");

    let text = show(dir.path(), &["Repository", "--resolved"]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.lines()
            .any(|l| l.contains("question: What does this repository hold?")
                && l.contains("# seikika.yaml#/kinds/")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.contains("relations: ") && l.contains("Apps installed")),
        "{text}"
    );
}

#[test]
fn without_resolved_prints_the_keys_as_written() {
    let dir = portal();
    let out = show(dir.path(), &["Repository"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with("# Repository display (seikika.yaml#/kinds/"),
        "{text}"
    );
    assert!(text.contains("^installedOn: Apps installed"), "{text}");
}

#[test]
fn an_unknown_kind_exits_2_and_lists_the_kinds() {
    let dir = portal();
    let out = show(dir.path(), &["Nothing"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("no kind Nothing") && err.contains("Repository"),
        "{err}"
    );
}
