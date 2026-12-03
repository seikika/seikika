//! `seikika display show`, `preview` and `eject`: a kind's display keys, the page they resolve to
//! with the file that set each key, one entity's page with its expressions evaluated, and the page
//! as a component with one slot per section (entity-pages.md §5, §6).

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
        "page": {"sections": [{"id": "notes", "after": "what", "question": "What should I know?",
            "blocks": [
                {"note": {"text": "This is ${entity.id}."}},
                {"note": {"when": "false", "text": "Never shown."}},
            ]}]},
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

fn preview(portal: &Path, args: &[&str]) -> Output {
    let invocation = "seikika display preview";
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(invocation.split_whitespace().skip(1))
        .args(args)
        .arg("--portal")
        .arg(portal)
        .arg("--fixtures")
        .output()
        .unwrap()
}

#[test]
fn preview_lays_out_one_entity_with_its_expressions_evaluated() {
    let dir = portal();
    let out = preview(dir.path(), &["Repository", "-o", "json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let id = v["id"].as_str().unwrap();
    assert_eq!(
        v["blocks"]["notes/0"]["params"]["text"],
        format!("This is {id}.")
    );
    assert_eq!(v["blocks"]["notes/1"], json!({"hidden": true}));

    let md = preview(dir.path(), &["Repository", "--entity", id]);
    let md = String::from_utf8_lossy(&md.stdout);
    assert!(
        md.contains(&format!("## What should I know?\n\nThis is {id}.\n")),
        "{md}"
    );
    assert!(!md.contains("Never shown."), "{md}");
    let at = |heading: &str| {
        md.find(heading)
            .unwrap_or_else(|| panic!("{heading}: {md}"))
    };
    // `after: what` places the new section before the template's next one.
    assert!(at("## What should I know?") < at("## How good is it?"));

    let html = preview(dir.path(), &["Repository", "--entity", id, "-o", "html"]);
    let html = String::from_utf8_lossy(&html.stdout);
    assert!(
        html.contains(&format!("location.hash=\"#entity/{id}\"")),
        "the page opens on the entity"
    );
}

#[test]
fn preview_rejects_an_entity_of_another_kind() {
    let dir = portal();
    let out = preview(dir.path(), &["Repository", "--entity", "nothing:here"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no entity nothing:here"));
}

fn eject(portal: &Path, kind: &str) -> Output {
    let invocation = "seikika display eject";
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(invocation.split_whitespace().skip(1))
        .arg(kind)
        .arg("--portal")
        .arg(portal)
        .output()
        .unwrap()
}

/// The `name` of each slot in an ejected component, in order.
fn slots(component: &str) -> Vec<&str> {
    component
        .split("<component :is=\"'slot'\" name=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect()
}

#[test]
fn eject_writes_one_slot_per_section_of_the_resolved_page() {
    let dir = portal();
    let out = eject(dir.path(), "Repository");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let sfc = String::from_utf8_lossy(&out.stdout);
    // The added section follows `what`, and the hidden `act` has no slot.
    assert_eq!(
        slots(&sfc),
        [
            "what", "notes", "good", "better", "relate", "code", "fields"
        ],
        "{sfc}"
    );
    assert!(sfc.contains("<!-- What should I know? -->"), "{sfc}");
    assert!(sfc.contains("kind: \"Repository\""), "{sfc}");

    let out = eject(dir.path(), "Nothing");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no kind Nothing"));
}

/// The Storybook story for an ejected page renders this file; it must stay what eject prints.
#[test]
fn the_ejected_crate_story_matches_eject() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = eject(&root.join(".seikika"), "Crate");
    assert!(out.status.success());
    let committed =
        std::fs::read_to_string(root.join("npm/report-ui/stories/ejected/CratePage.vue")).unwrap();
    assert_eq!(
        committed,
        String::from_utf8_lossy(&out.stdout),
        "regenerate with: seikika display eject Crate --portal .seikika > npm/report-ui/stories/ejected/CratePage.vue"
    );
}
