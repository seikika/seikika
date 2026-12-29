//! Reconcile three CLI runs by identity. Never reward dropping a hard edit.
use super::{BTreeMap, Path, Value, json, read};

fn index(path: &str) -> BTreeMap<String, Value> {
    let report = read(Path::new(path));
    assert_eq!(report["failed"], 0, "{path}");
    let mut rows = BTreeMap::new();
    for edit in report["mutations"].as_array().unwrap() {
        let key = ["scorecard", "rule", "id"]
            .map(|k| edit[k].as_str().unwrap())
            .join("/");
        for result in [&edit["portal"], &edit["package"], edit] {
            if result["status"] == "killed" {
                assert!(
                    result["witness"].as_str().is_some_and(|w| !w.is_empty()),
                    "{key}"
                );
            }
        }
        assert_eq!(
            edit["status"] == "killed",
            edit["portal"]["status"] == "killed" || edit["package"]["status"] == "killed",
            "{key}"
        );
        assert!(rows.insert(key, edit.clone()).is_none(), "duplicate edit");
    }
    rows
}

fn same_check(before: &Value, after: &Value, key: &str) {
    for field in ["original", "replacement"] {
        assert_eq!(before[field], after[field], "{key}");
    }
}

pub(super) fn compare(paths: &[String]) {
    let [original, base, current] = paths else {
        panic!("panel requires original, merged and updated CLI reports")
    };
    let original = index(original);
    let base = index(base);
    let current = index(current);
    assert_eq!(original.len(), 946);
    assert!(
        base.keys().eq(current.keys()),
        "changed mutation population"
    );
    for (key, old) in &original {
        same_check(old, &base[key], key);
        assert_eq!(
            old["portal"]["status"], base[key]["portal"]["status"],
            "{key}"
        );
    }
    let mut panel = BTreeMap::new();
    for (key, before) in &base {
        let after = &current[key];
        same_check(before, after, key);
        if before["status"] == "killed" {
            assert_eq!(after["status"], "killed", "lost detection {key}");
        }
        if !original.contains_key(key) || before["portal"]["status"] == "killed" {
            continue;
        }
        let row = json!({
            "original_status": before["portal"]["status"],
            "package": before["package"]["name"],
            "package_before": before["package"]["status"],
            "portal_after": after["portal"]["status"],
            "package_after": after["package"]["status"],
            "status": after["status"], "witness": after["witness"],
        });
        panel.insert(key, row);
    }
    assert_eq!(panel.len(), 279);
    println!("{}", serde_json::to_string_pretty(&panel).unwrap());
}
