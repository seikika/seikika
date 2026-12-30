//! Build identical negative fixtures for the model tests and the CLI parity check.
use serde_json::Value;
use std::path::Path;
pub(super) fn scratch_copy(from: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(from, dir.path());
    dir
}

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

/// Set (or, with `null`, remove) the value at a JSON pointer, creating the final key if needed.
fn set_pointer(doc: &mut Value, pointer: &str, value: &Value) {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = doc
        .pointer_mut(parent)
        .unwrap_or_else(|| panic!("no parent for {pointer}"));
    match parent {
        Value::Object(map) => {
            if value.is_null() {
                assert!(map.remove(key).is_some(), "nothing to remove at {pointer}");
            } else {
                map.insert(key.to_string(), value.clone());
            }
        }
        Value::Array(items) => items[key.parse::<usize>().unwrap()] = value.clone(),
        _ => panic!("{pointer}: parent is not a container"),
    }
}

pub(super) fn apply(dir: &Path, case: &Value) {
    if let Some(sets) = case.get("set").and_then(Value::as_object) {
        let path = dir.join("seikika.yaml");
        let mut doc: Value =
            serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for (pointer, value) in sets {
            set_pointer(&mut doc, pointer, value);
        }
        std::fs::write(&path, serde_norway::to_string(&doc).unwrap()).unwrap();
    }
    if let Some(fx) = case.get("fixture") {
        let path = dir.join(fx["file"].as_str().unwrap());
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(&serde_json::to_string(&fx["line"]).unwrap());
        text.push('\n');
        std::fs::write(&path, text).unwrap();
    }
}
