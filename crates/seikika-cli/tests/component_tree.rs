//! Component standards remain local across a checkout, including repeated names and deep paths.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(path: &Path, verb: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .arg(verb)
        .arg(path)
        .args(args)
        .output()
        .unwrap()
}

fn output(path: &Path, verb: &str, args: &[&str]) -> Value {
    let result = run(path, verb, args);
    assert!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/nested-monorepo/.seikika")
}

#[test]
fn monorepo_scores_each_component_and_preserves_gitlab_parent_edges() {
    let root = fixture();
    let validated = output(&root, "validate", &["--tree", "--format", "json"]);
    assert_eq!(validated["portals"].as_array().unwrap().len(), 4);
    let tree = output(&root, "report", &["--fixtures", "--tree"]);
    assert_eq!(tree["scores"], json!({}));
    let children = &tree["children"];
    let payments = &children[0];
    assert_eq!(payments["key"], "payments");
    let rust = &payments["report"]["children"][0];
    assert_eq!(rust["key"], "runtime");
    let web = &children[1];
    assert_eq!(web["key"], "web");
    assert_eq!(rust["report"]["portalName"], web["report"]["portalName"]);
    assert_eq!(
        rust["report"]["scores"]["file-size"]["file-size:src/lib.rs"]["level"],
        "within-limit"
    );
    assert_eq!(
        web["report"]["scores"]["file-size"]["file-size:src/app.ts"]["level"],
        "none"
    );
    assert!(rust["report"].get("actions").is_none());
    let entities = &tree["entities"];
    let mut target = "project:71";
    for parent in [
        "group:acme/commerce/payments/platform",
        "group:acme/commerce/payments",
        "group:acme/commerce",
        "group:acme",
    ] {
        assert_eq!(entities[target]["relations"]["out"][0]["to"], parent);
        target = parent;
    }
    let standalone = output(&root, "report", &["--fixtures", "-o", "json"]);
    assert!(standalone.get("children").is_none());
}

fn manifest(components: Value) -> Value {
    json!({"apiVersion":"seikika.com/v1alpha1", "portal":{"name":"same","owner":"group:platform","seikika":"0.1"},"federation":{"components": components}})
}

fn write(path: &Path, doc: &Value) {
    std::fs::write(path, doc.to_string()).unwrap();
}

#[test]
fn deep_tree_accepts_an_alias_beyond_eight_levels() {
    let dir = tempfile::tempdir().unwrap();
    let depth = 150;
    let base = json!({"name":"Thing", "identityFrom":["connector:source"],"sources":{"default":["connector:source"]},"fields":{"title":{"type":"string"}},"map":[{"from":"source/thing","id":"'thing:one'","set":"{'title': record.title}"}]});
    let data = dir.path().join("fixtures");
    std::fs::create_dir(&data).unwrap();
    write(
        &data.join("source.ndjson"),
        &json!({"type":"record","kind":"thing","externalId":"one","data":{"title":"One"}}),
    );
    for n in 0..=depth {
        let mut doc = manifest(if n < depth {
            json!({"child":{"directory":".", "portal":format!("{}.json",n+1)}})
        } else {
            json!({})
        });
        doc["kinds"] = json!([base]);
        doc["connectors"] =
            json!([{"name":"source","runtime":"remote","package":"source","records":["thing"]}]);
        if n == 0 {
            doc["federation"]["catalogAliases"] = json!([{"source":vec!["child";depth],"kind":"Thing","from":"thing:one","to":"thing:one"}]);
        }
        write(&dir.path().join(format!("{n}.json")), &doc);
    }
    let tree = output(
        &dir.path().join("0.json"),
        "report",
        &["--tree", "--fixtures"],
    );
    assert_eq!(
        tree["catalogAliases"][0]["source"]
            .as_array()
            .unwrap()
            .len(),
        depth
    );
    let rows = tree["sourceTree"].as_array().unwrap();
    assert_eq!(rows.len(), depth);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row["parent"], index);
        assert_eq!(row["key"], "child");
    }
    assert_eq!(
        rows.last().unwrap()["report"]["catalog"]["Thing"],
        json!(["thing:one"])
    );

    // Re-import the actual publication at another federation boundary. A nested
    // JSON object per edge would already exceed the artifact decoder's budget.
    write(&dir.path().join("published.json"), &tree);
    let base_path = dir.path().join(format!("{depth}.json"));
    let mut parent: Value = serde_json::from_slice(&std::fs::read(base_path).unwrap()).unwrap();
    let mut path = vec!["release"];
    path.extend(vec!["child"; depth]);
    parent["federation"] = json!({
        "reportSources":{"release":{"title":"Published project","path":"published.json","public":true}},
        "catalogAliases":[{"source":path,"kind":"Thing","from":"thing:one","to":"thing:one"}]
    });
    let publisher = dir.path().join("publisher.json");
    write(&publisher, &parent);
    let republished = output(&publisher, "report", &["--tree", "--fixtures"]);
    assert_eq!(
        republished["sourceTree"].as_array().unwrap().len(),
        depth + 1
    );
    assert_eq!(republished["catalogAliases"][0]["source"], json!(path));
}

#[test]
fn refuses_repeated_manifests_missing_children_and_directory_escapes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("seikika.json");
    for (component, reason) in [
        (
            json!({"directory":".", "portal":"seikika.json"}),
            "already belongs",
        ),
        (json!({"directory":"lost"}), "lost"),
        (json!({"directory":"../outside"}), "relative"),
    ] {
        write(&root, &manifest(json!({"loop": component})));
        let result = run(&root, "validate", &["--tree", "--format", "json"]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains(reason));
    }
    #[cfg(unix)]
    {
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path(), dir.path().join("sibling")).unwrap();
        write(&root, &manifest(json!({"escape":{"directory":"sibling"}})));
        let result = run(&root, "report", &["--tree", "--fixtures"]);
        assert!(String::from_utf8_lossy(&result.stderr).contains("resolves outside"));
        assert!(!result.status.success());
    }
}

#[test]
fn a_component_cannot_replace_a_discovered_portal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("root.json");
    let mut root = manifest(json!({"web":{"directory":".","portal":"web.json"}}));
    root["federation"]["portals"] = json!("Portal");
    root["connectors"] =
        json!([{"name":"inventory","runtime":"remote","package":"inventory","records":["portal"]}]);
    root["kinds"] = json!([{"name":"Portal","identityFrom":["connector:inventory"],"sources":{"default":["connector:inventory"]},
        "fields":{"key":{"type":"string"},"report":{"type":"object"}},
        "map":[{"from":"inventory/portal","id":"'portal:' + record.key","set":"record"}]}]);
    write(&path, &root);
    root.as_object_mut().unwrap().remove("federation");
    write(&dir.path().join("web.json"), &root);
    let fixtures = dir.path().join("fixtures");
    std::fs::create_dir(&fixtures).unwrap();
    write(
        &fixtures.join("inventory.ndjson"),
        &json!({"type":"record","kind":"portal","externalId":"inventory:web",
        "data":{"key":"web","report":{"portal":"Published storefront","catalog":{},"scorecards":{},"scores":{}}}}),
    );
    let result = run(&path, "report", &["--tree", "--fixtures"]);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("local component \"web\" conflicts with a published child")
    );
}

#[test]
fn a_parent_page_composes_its_components_without_their_restricted_fields() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("fixtures");
    std::fs::create_dir(&data).unwrap();
    write(
        &data.join("source.ndjson"),
        &json!({"type":"record","kind":"thing","externalId":"one","data":{"title":"One","secret":"hunter2"}}),
    );
    let kind = json!({"name":"Thing", "identityFrom":["connector:source"],"sources":{"default":["connector:source"]},
        "fields":{"title":{"type":"string"},"secret":{"type":"string","facet":"security"}},
        "map":[{"from":"source/thing","id":"'thing:one'","set":"{'title': record.title, 'secret': record.secret}"}]});
    for (file, components) in [
        (
            "parent.json",
            json!({"child":{"directory":".", "portal":"child.json"}}),
        ),
        ("child.json", json!({})),
    ] {
        let mut doc = manifest(components);
        doc["portal"]["name"] = json!(file.trim_end_matches(".json"));
        doc["kinds"] = json!([kind]);
        doc["connectors"] =
            json!([{"name":"source","runtime":"remote","package":"source","records":["thing"]}]);
        write(&dir.path().join(file), &doc);
    }
    let tree = output(
        &dir.path().join("parent.json"),
        "report",
        &["--tree", "--fixtures"],
    );
    let federated = &tree["federated"];
    // Both portals report the entity, so each one's page says so and what each reported.
    for path in ["", "child"] {
        let index = federated["views"][path]["thing:one"]["page"]
            .as_u64()
            .unwrap();
        let page = &federated["pages"][index as usize];
        assert_eq!(page["term"]["name"], "Thing", "{path}: {page}");
        assert_eq!(page["sources"].as_array().unwrap().len(), 2, "{path}");
    }
    assert!(
        !tree["federated"].to_string().contains("hunter2"),
        "{}",
        tree["federated"]
    );
    // The component's own publication carries no federation keys: it has no components.
    assert!(tree["children"][0]["report"].get("federated").is_none());
}
