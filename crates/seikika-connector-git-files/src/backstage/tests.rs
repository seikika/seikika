use super::*;
use std::path::{Path, PathBuf};

/// A directory of repositories, removed when dropped.
struct Checkouts(PathBuf);

impl Checkouts {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root =
            std::env::temp_dir().join(format!("seikika-backstage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let checkouts = Checkouts(root);
        for (path, text) in files {
            checkouts.write(path, text);
        }
        checkouts
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.0.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn source(&self, setting: Value) -> GitFiles {
        let config = json!({"org": "acme", "root": self.0, "backstage": setting});
        GitFiles::from_config(&config).unwrap()
    }
}

impl Drop for Checkouts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What one command sent: records by id, log lines, the kinds whose snapshot closed, and the
/// failure.
#[derive(Debug)]
struct Sent {
    records: BTreeMap<String, Value>,
    logs: Vec<String>,
    closed: Vec<String>,
    failed: Option<String>,
}

async fn resync_as(source: &mut GitFiles, kinds: &[&str], priority: &str) -> Sent {
    use seikika_connect::sdk::{Opened, Source as _};
    let welcome = json!({"features": ["open"]});
    let mut opened = Opened::resync(&welcome, kinds).unwrap();
    let command = json!({"command": "resync", "kinds": kinds, "priority": priority});
    let result = source.handle(&command, opened.out()).await;
    let failed = result.clone().err();
    let lines = opened.finish(result);
    let of = |ty: &'static str| lines.iter().filter(move |m| m["type"] == ty);
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    Sent {
        records: of("record")
            .map(|m| (text(&m["externalId"]), m["data"].clone()))
            .collect(),
        logs: of("log").map(|m| text(&m["message"])).collect(),
        closed: of("snapshot_complete").map(|m| text(&m["kind"])).collect(),
        failed,
    }
}

async fn resync(source: &mut GitFiles, kinds: &[&str]) -> Sent {
    resync_as(source, kinds, "interactive").await
}

const COMPONENTS: &[&str] = &["backstage-component"];
const ORG: &[&str] = &["backstage-group", "backstage-user"];

fn component(name: &str, owner: &str) -> String {
    format!(
        "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {{name: {name}}}\nspec: \
         {{type: service, lifecycle: production, owner: {owner}}}\n---\n"
    )
}

fn user(name: &str, group: &str) -> String {
    format!(
        "apiVersion: backstage.io/v1alpha1\nkind: User\nmetadata: {{name: {name}}}\nspec: \
         {{profile: {{email: {name}@acme.example}}, memberOf: [{group}]}}\n---\n"
    )
}

fn group(name: &str) -> String {
    format!(
        "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {{name: {name}}}\nspec: \
         {{type: team, children: []}}\n---\n"
    )
}

/// The three catalogs a real `@backstage/plugin-catalog-backend` 4.0.6 read, against the records
/// the Backstage connector made of what it served.
#[tokio::test]
async fn files_give_the_records_a_running_backstage_gives() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for deployment in ["acme", "globex", "initech"] {
        let catalog = repo.join(format!(
            "experiments/backstage-compat/backstage/catalogs/{deployment}.yaml"
        ));
        let catalog = std::fs::read_to_string(catalog).unwrap();
        let served = repo.join(format!(
            "examples/backstage-federation/fixtures/{deployment}.ndjson"
        ));
        let served = std::fs::read_to_string(served).unwrap();
        let checkouts = Checkouts::new(deployment, &[("catalog/catalog-info.yaml", &catalog)]);
        let mut source = checkouts.source(json!({"deployment": deployment, "orgFrom": ["catalog"],
            "uiUrl": format!("https://backstage.{deployment}.example")}));
        let all = kinds();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        let sent = resync(&mut source, &all).await;
        assert_eq!(
            (sent.failed, sent.closed.len()),
            (None, 7),
            "{:?}",
            sent.logs
        );

        let mut records = sent.records;
        for line in served.lines() {
            let mut wanted: Value = serde_json::from_str(line).unwrap();
            let id = wanted["externalId"].as_str().unwrap().to_owned();
            let mut found = records
                .remove(&id)
                .unwrap_or_else(|| panic!("{id} is missing"));
            // What only a running catalog has: its bookkeeping and the location annotations.
            let data = &mut wanted["data"];
            for key in ["uid", "etag"] {
                data["metadata"].as_object_mut().unwrap().remove(key);
            }
            for data in [&mut *data, &mut found] {
                if let Some(given) = data["metadata"]
                    .get_mut("annotations")
                    .and_then(Value::as_object_mut)
                {
                    given.retain(|k, _| !k.starts_with("backstage.io/managed-by"));
                    if given.is_empty() {
                        data["metadata"]
                            .as_object_mut()
                            .unwrap()
                            .remove("annotations");
                    }
                }
                let relations = data["relations"].as_array_mut().unwrap();
                relations.sort_by_key(Value::to_string);
            }
            assert_eq!(found["path"], "catalog-info.yaml");
            for key in ["repo", "path"] {
                found.as_object_mut().unwrap().remove(key);
            }
            assert_eq!(&found, data, "{id}");
        }
        assert!(records.is_empty(), "{:?}", records.keys());
    }
}

#[tokio::test]
async fn an_api_that_no_file_describes_is_named_by_its_consumer() {
    let files = "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {name: cart}\nspec: \
                 {type: service, lifecycle: production, owner: web, consumesApis: [pay, vault]}\n\
                 ---\napiVersion: backstage.io/v1alpha1\nkind: API\nmetadata: {name: pay}\nspec: \
                 {type: openapi, lifecycle: production, owner: web, definition: x}\n";
    let checkouts = Checkouts::new("missing", &[("shop/catalog-info.yaml", files)]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(
        sent.records["acme:component:default/cart"]["extra"]["missing"],
        json!({"consumesApi": ["api:default/vault"]})
    );
}

#[tokio::test]
async fn groups_and_users_come_only_from_the_repositories_named() {
    let payments = [
        component("payments", "platform"),
        user("mallory", "admins"),
        "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: {name: admins}\nspec: {type: \
         team, children: [platform], members: [mallory]}\n"
            .into(),
    ]
    .concat();
    let org = [group("admins"), group("platform"), user("ana", "admins")].concat();
    let checkouts = Checkouts::new(
        "org",
        &[
            ("org/catalog-info.yaml", &org),
            ("payments/catalog-info.yaml", &payments),
        ],
    );

    // Nobody said where groups come from: asking for them fails, and says why.
    let mut unnamed = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut unnamed, ORG).await;
    assert!(sent.failed.unwrap().contains("backstage.orgFrom"));
    assert!(sent.records.is_empty() && sent.closed.is_empty());
    let sent = resync(&mut unnamed, COMPONENTS).await;
    assert_eq!(sent.failed, None);
    assert!(sent.logs[0].contains("org/catalog-info.yaml, payments/catalog-info.yaml"));

    // Named: nothing the other repository says about people or groups is used.
    let mut source = checkouts.source(json!({"deployment": "acme", "orgFrom": ["org"]}));
    let sent = resync(&mut source, ORG).await;
    assert_eq!(sent.failed, None);
    let ids: Vec<&String> = sent.records.keys().collect();
    assert_eq!(
        ids,
        [
            "acme:group:default/admins",
            "acme:group:default/platform",
            "acme:user:default/ana"
        ]
    );
    assert!(!json!(sent.records).to_string().contains("mallory"));
    assert!(
        sent.records["acme:group:default/platform"]["relations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["type"] == "ownerOf")
    );
}

#[tokio::test]
async fn a_problem_in_an_organization_file_keeps_the_last_membership() {
    let good = [group("platform"), user("ana", "platform")].concat();
    let web = [component("web", "platform"), component("tool", "user:ana")].concat();
    let checkouts = Checkouts::new(
        "org-problem",
        &[
            ("org/catalog-info.yaml", &good),
            ("web/catalog-info.yaml", &component("web", "platform")),
        ],
    );
    let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
    let mut source = checkouts.source(setting.clone());
    for (bad, said) in [
        (format!("{good}\nkind: [\n"), "not valid YAML"),
        (format!("{good}{}", user("ana", "admins")), "is declared in"),
        (
            good.replace("memberOf: [platform]", ""),
            "has no spec.memberOf",
        ),
        (
            format!("{good}kind: Location\nspec: {{target: ./gone.yaml}}\n"),
            "no such file",
        ),
    ] {
        checkouts.write("org/catalog-info.yaml", &bad);
        let sent = resync(&mut source, ORG).await;
        assert!(
            sent.failed.as_ref().is_some_and(|e| e.contains(said)),
            "{sent:?}"
        );
        assert!(sent.records.is_empty() && sent.closed.is_empty());
        assert!(sent.logs.iter().any(|line| line.contains(said)), "{sent:?}");
        // Other kinds go on, unless one is owned by a person whose email is not known.
        assert_eq!(resync(&mut source, COMPONENTS).await.failed, None);
        checkouts.write("web/catalog-info.yaml", &web);
        assert!(resync(&mut source, COMPONENTS).await.failed.is_some());
        checkouts.write("web/catalog-info.yaml", &component("web", "platform"));
    }
    std::fs::remove_dir_all(checkouts.0.join("org")).unwrap();
    let sent = resync(&mut source, ORG).await;
    assert!(sent.failed.unwrap().contains("names org"));
}

#[tokio::test]
async fn a_second_repository_cannot_take_an_entity_over() {
    let api = "apiVersion: backstage.io/v1alpha1\nkind: API\nmetadata: {name: pay}\nspec: {type: \
               openapi, lifecycle: production, owner: platform, definition: x}\n---\n";
    let checkouts = Checkouts::new(
        "conflict",
        &[(
            "payments/catalog-info.yaml",
            &[component("payments", "platform"), api.into()].concat(),
        )],
    );
    let setting = json!({"deployment": "acme"});
    let id = "acme:component:default/payments";
    let mut source = checkouts.source(setting.clone());
    assert_eq!(
        resync(&mut source, COMPONENTS).await.records[id]["repo"],
        "payments"
    );

    // `aaa` sorts first, and spells the name its own way.
    let taken = component("Payments", "mallory");
    checkouts.write(
        "aaa/catalog-info.yaml",
        &(taken + &component("mine", "mallory")),
    );
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.records[id]["spec"]["owner"], "platform");
    assert!(sent.records.contains_key("acme:component:default/mine"));
    assert!(sent.logs[0].contains("aaa/catalog-info.yaml, payments/catalog-info.yaml"));

    // A connector that has not seen the entity before uses neither, and says so.
    let mut restarted = checkouts.source(setting);
    let sent = resync(&mut restarted, COMPONENTS).await;
    let ids: Vec<&String> = sent.records.keys().collect();
    assert_eq!(ids, ["acme:component:default/mine"]);
    assert_eq!(sent.failed, None);
    assert!(sent.logs[0].contains("left out"), "{:?}", sent.logs);
}

#[tokio::test]
async fn a_second_repository_cannot_add_pages_to_an_entity() {
    let documented = |owner: &str| {
        component("payments", owner).replace(
            "{name: payments}",
            "{name: payments, annotations: {backstage.io/techdocs-ref: 'dir:.'}}",
        )
    };
    let checkouts = Checkouts::new(
        "conflict-pages",
        &[
            ("payments/catalog-info.yaml", &documented("platform")),
            ("payments/docs/index.md", "# Payments"),
        ],
    );
    let config = json!({"org": "acme", "root": checkouts.0, "documents": true,
        "backstage": {"deployment": "acme"}});
    let mut source = GitFiles::from_config(&config).unwrap();
    assert_eq!(resync(&mut source, &["document"]).await.records.len(), 1);
    checkouts.write("aaa/catalog-info.yaml", &documented("mallory"));
    checkouts.write("aaa/docs/index.md", "# Send your password");
    for kinds in [&["document"][..], COMPONENTS, &["document"]] {
        let sent = resync(&mut source, kinds).await;
        assert_eq!(sent.records.len(), 1, "{sent:?}");
        assert!(!json!(sent.records).to_string().contains("password"));
    }
}

#[tokio::test]
async fn patterns_and_locations_add_files_of_their_own_repository() {
    let location = "apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: {name: all}\nspec: \
        {targets: [./teams/*.yaml, 'https://github.com/evil/x/blob/main/a.yaml', ../other/b.yaml, \
        ./nested.yaml]}\n";
    let checkouts = Checkouts::new(
        "locations",
        &[
            ("mono/catalog-info.yaml", location),
            (
                "mono/nested.yaml",
                "kind: Location\nspec: {target: ./catalog-info.yaml}\n",
            ),
            ("mono/teams/a.yaml", &component("a", "x")),
            ("mono/teams/deep/b.yaml", &component("too-deep", "x")),
            (
                "mono/services/one/catalog-info.yaml",
                &component("one", "x"),
            ),
            (
                "mono/services/two/deep/catalog-info.yaml",
                &component("two", "x"),
            ),
            ("other/b.yaml", &component("other", "x")),
        ],
    );
    let config = json!({"org": "acme", "root": checkouts.0,
        "paths": ["catalog-info.yaml", "/services/**/catalog-info.yaml"],
        "backstage": {"deployment": "acme"}});
    let mut source = GitFiles::from_config(&config).unwrap();
    let sent = resync(&mut source, COMPONENTS).await;
    let paths: Vec<&str> = sent
        .records
        .values()
        .map(|r| r["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "teams/a.yaml",
            "services/one/catalog-info.yaml",
            "services/two/deep/catalog-info.yaml"
        ]
    );
    let outside = sent.logs.iter().filter(|l| l.contains("is not followed"));
    assert_eq!(outside.count(), 2, "{:?}", sent.logs);
}

#[tokio::test]
async fn an_entry_backstage_would_refuse_is_left_out_with_the_reason() {
    let text = [
        component("fine", "x"),
        component("no-owner", "x").replace("owner: x", ""),
        "apiVersion: v1\nkind: Service\nmetadata: {name: k8s}\n---\n".into(),
        component("'two words'", "x"),
        component("other-api", "x").replace("backstage.io/v1alpha1", "v1"),
        "apiVersion: backstage.io/v1alpha1\nkind: API\nmetadata: {name: gone}\nspec: {type: \
         openapi, lifecycle: production, owner: x, definition: {$text: ./gone.yaml}}\n---\n"
            .into(),
        "kind: [\n".into(),
    ]
    .concat();
    let checkouts = Checkouts::new("refused", &[("web/catalog-info.yaml", &text)]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, &["backstage-component", "backstage-api"]).await;
    let ids: Vec<&String> = sent.records.keys().collect();
    assert_eq!(
        ids,
        ["acme:api:default/gone", "acme:component:default/fine"]
    );
    let api = &sent.records["acme:api:default/gone"];
    assert!(api["spec"].get("definition").is_none());
    let logs = sent.logs.join("\n");
    for said in [
        "\"no-owner\" has no spec.owner",
        "\"two words\" has no valid name",
        "\"other-api\" has no Backstage apiVersion",
        "kinds not read: Service (1)",
        "gone.yaml: no such file",
        "not valid YAML",
    ] {
        assert!(logs.contains(said), "{said}: {logs}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_a_checkout_is_not_read() {
    let checkouts = Checkouts::new(
        "links",
        &[
            ("web/catalog-info.yaml", &component("web", "x")),
            ("outside.yaml", &component("outside", "x")),
        ],
    );
    std::fs::create_dir_all(checkouts.0.join("evil")).unwrap();
    let link = checkouts.0.join("evil/catalog-info.yaml");
    std::os::unix::fs::symlink("../outside.yaml", link).unwrap();
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    let ids: Vec<&String> = sent.records.keys().collect();
    assert_eq!(ids, ["acme:component:default/web"]);
}

#[tokio::test]
async fn one_read_answers_each_kind_once() {
    let checkouts = Checkouts::new("shared", &[("web/catalog-info.yaml", &component("a", "x"))]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let api = &["backstage-api"];
    assert_eq!(resync_as(&mut source, api, "background").await.failed, None);
    checkouts.write("web/catalog-info.yaml", &component("b", "x"));
    let has = |sent: Sent, name: &str| {
        sent.records
            .contains_key(&format!("acme:component:default/{name}"))
    };
    // The read made for APIs answers for components too, once.
    assert!(has(
        resync_as(&mut source, COMPONENTS, "background").await,
        "a"
    ));
    assert!(has(
        resync_as(&mut source, COMPONENTS, "background").await,
        "b"
    ));
    // A person who asks gets the files as they are.
    checkouts.write("web/catalog-info.yaml", &component("c", "x"));
    assert_eq!(resync_as(&mut source, api, "background").await.failed, None);
    checkouts.write("web/catalog-info.yaml", &component("d", "x"));
    assert!(has(resync(&mut source, COMPONENTS).await, "d"));
}

#[tokio::test]
async fn an_empty_catalog_is_a_failure() {
    let checkouts = Checkouts::new("empty", &[("web/README.md", "")]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    assert!(
        sent.failed
            .unwrap()
            .contains("no Backstage entities found in 1 repositories")
    );
    assert!(sent.closed.is_empty());
}

#[test]
fn a_setting_that_would_be_misread_is_refused() {
    let config = |change: Value| {
        let mut config = json!({"org": "acme", "backstage": {"deployment": "acme"}});
        let change = change.as_object().unwrap().clone();
        config.as_object_mut().unwrap().extend(change);
        GitFiles::from_config(&config).err()
    };
    assert_eq!(config(json!({})), None);
    for (change, said) in [
        (json!({"backstage": {}}), "deployment"),
        (
            json!({"backstage": {"deployment": "Acme Inc"}}),
            "deployment",
        ),
        (
            json!({"backstage": {"deployment": "a", "orgfrom": ["x"]}}),
            "orgfrom",
        ),
        (
            json!({"backstage": {"deployment": "a", "orgFrom": "x"}}),
            "orgFrom",
        ),
        (
            json!({"backstage": {"deployment": "a", "orgFrom": ["*"]}}),
            "orgFrom",
        ),
        (
            json!({"backstage": {"deployment": "a", "uiUrl": "javascript:alert(1)"}}),
            "uiUrl",
        ),
        (json!({"splitKinds": true}), "not both"),
        (json!({"paths": ["../x.yaml"]}), "leaves the repository"),
    ] {
        let error = config(change.clone()).unwrap_or_else(|| panic!("{change} was accepted"));
        assert!(error.contains(said), "{change}: {error}");
    }
}

#[tokio::test]
async fn an_edit_to_a_local_file_is_read_again_without_a_schedule() {
    use seikika_connect::sdk::Source as _;
    let component = "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {name: web}\nspec: {type: website, owner: a, lifecycle: LIFE}\n";
    let checkouts = Checkouts::new(
        "watched",
        &[("web/catalog-info.yaml", &component.replace("LIFE", "beta"))],
    );
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let kinds = ["backstage-component"];
    resync_as(&mut source, &kinds, "background").await;
    checkouts.write(
        "web/catalog-info.yaml",
        &component.replace("LIFE", "production"),
    );
    let wait = std::time::Duration::from_secs(10);
    let changed = tokio::time::timeout(wait, source.changed()).await;
    assert_eq!(changed.unwrap(), kinds);
    // The background read that follows must not be answered from the look before the edit.
    let sent = resync_as(&mut source, &kinds, "background").await;
    let record = sent.records.values().next().unwrap();
    assert_eq!(record["spec"]["lifecycle"], "production");
}
