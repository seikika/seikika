use super::*;
use crate::hosts::tests::{HOSTS, on_disk, source_on};
use std::path::{Path, PathBuf};

/// A directory of repositories, removed when dropped, and the host that serves it if one does.
struct Checkouts(PathBuf, Option<(&'static str, String)>);

impl Checkouts {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root =
            std::env::temp_dir().join(format!("seikika-backstage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let checkouts = Checkouts(root, None);
        for (path, text) in files {
            checkouts.write(path, text);
        }
        checkouts
    }

    /// The same, read through `host` if one is given.
    async fn on(host: Option<&'static str>, name: &str, files: &[(&str, &str)]) -> Self {
        let mut checkouts = Self::new(&format!("{name}-{}", host.unwrap_or("disk")), files);
        if let Some(host) = host {
            checkouts.1 = Some((host, on_disk(host, checkouts.0.clone()).await));
        }
        checkouts
    }

    /// Take a repository away on purpose: a host lists it no more, and a checkout is left empty.
    fn empty(&self, name: &str) {
        std::fs::remove_dir_all(self.0.join(name)).unwrap();
        if self.1.is_none() {
            std::fs::create_dir(self.0.join(name)).unwrap();
        }
    }

    /// What the reader calls the repository in the directory `name`.
    fn repo(&self, name: &str) -> String {
        match self.1 {
            Some(("azure-devops" | "bitbucket-data-center", _)) => format!("PAY/{name}"),
            _ => name.to_owned(),
        }
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.0.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn source(&self, mut setting: Value) -> GitFiles {
        if let Some((host, url)) = &self.1 {
            for name in setting["orgFrom"].as_array_mut().into_iter().flatten() {
                *name = self.repo(name.as_str().unwrap()).into();
            }
            return source_on(host, url, json!({"backstage": setting}));
        }
        let config = json!({"org": "acme", "root": self.0, "backstage": setting});
        GitFiles::from_config(&config).unwrap()
    }
}

impl Drop for Checkouts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What one command sent to a serving portal.
#[derive(Debug, Default)]
struct Sent {
    records: BTreeMap<String, Value>,
    logs: Vec<String>,
    closed: Vec<String>,
    /// Why a read that sent something counts as failed.
    reasons: Vec<String>,
    /// What the portal would keep for the next start.
    kept: Option<String>,
    failed: Option<String>,
}

async fn resync_as(source: &mut GitFiles, kinds: &[&str], priority: &str) -> Sent {
    use seikika_connect::sdk::{Opened, Source as _};
    let welcome = json!({"features": ["open", "connector_state"]});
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
        reasons: of("complete")
            .flat_map(|m| m["errors"].as_array().cloned().unwrap_or_default())
            .map(|e| text(&e["message"]))
            .collect(),
        kept: of("state").map(|m| text(&m["cursor"])).next_back(),
        failed,
    }
}

/// A new process that the portal gives what it kept after `sent`.
fn restarted(checkouts: &Checkouts, setting: &Value, sent: &Sent) -> GitFiles {
    use seikika_connect::sdk::Source as _;
    let mut source = checkouts.source(setting.clone());
    source.welcome(&json!({"state": sent.kept.as_ref().unwrap()}));
    source
}

/// Local checkouts, and every host.
fn places() -> impl Iterator<Item = Option<&'static str>> {
    std::iter::once(None).chain(HOSTS.map(Some))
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
    // An empty list says that no repository may, which is no fault.
    let mut nowhere = checkouts.source(json!({"deployment": "acme", "orgFrom": []}));
    let sent = resync(&mut nowhere, ORG).await;
    assert!(sent.failed.is_none() && sent.records.is_empty());
    assert_eq!(
        sent.closed.len(),
        ORG.len(),
        "a read that ended, with nobody in it"
    );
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
            ("web/catalog-info.yaml", &web),
        ],
    );
    let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
    let mut source = checkouts.source(setting.clone());
    // Establish the component holder while the membership itself is still unknown.
    checkouts.write(
        "org/catalog-info.yaml",
        &good.replace("memberOf: [platform]", ""),
    );
    assert_eq!(resync(&mut source, COMPONENTS).await.names(), ["web"]);
    for (bad, said) in [
        (format!("{good}\nkind: [\n"), "not valid YAML"),
        (good.replacen("---\n", "", 1), "duplicate entry"),
        (
            format!("{good}{}", user("ana", "admins")),
            "declared more than once",
        ),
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
        // Other kinds go on. One owned by a person whose email is not known stays as it was.
        assert_eq!(resync(&mut source, COMPONENTS).await.failed, None);
        let sent = resync(&mut source, COMPONENTS).await;
        let ids: Vec<&String> = sent.records.keys().collect();
        assert_eq!(ids, ["acme:component:default/web"]);
        assert!(
            sent.closed.is_empty() && sent.reasons[0].contains(said),
            "{sent:?}"
        );
    }
    std::fs::remove_dir_all(checkouts.0.join("org")).unwrap();
    let sent = resync(&mut source, ORG).await;
    assert!(sent.failed.unwrap().contains("names org"));
}

#[tokio::test]
async fn a_slip_in_an_organization_file_keeps_the_last_membership() {
    let good = [group("platform"), user("ana", "platform")].concat();
    let checkouts = Checkouts::new("org-slip", &[("org/catalog-info.yaml", &good)]);
    let mut source = checkouts.source(json!({"deployment": "acme", "orgFrom": ["org"]}));
    assert_eq!(resync(&mut source, ORG).await.records.len(), 2);
    for bad in [
        good.replace("kind: Group", "kind: Gruop"),
        good.replace("kind: User\n", ""),
        format!("{good}kind: Location\nspec: {{target: 'teams/{{x'}}\n"),
    ] {
        checkouts.write("org/catalog-info.yaml", &bad);
        let sent = resync(&mut source, ORG).await;
        assert_eq!(sent.records.len(), 2, "{bad}: {sent:?}");
        assert!(!sent.reasons.is_empty(), "{bad}: {sent:?}");
    }
}

const ALL: &[&str] = &["backstage-component", "backstage-group", "backstage-user"];

impl Sent {
    fn names(&self) -> Vec<&str> {
        let ids = self.records.keys();
        ids.map(|id| id.rsplit('/').next().unwrap()).collect()
    }
}

#[tokio::test]
async fn a_broken_file_keeps_what_it_declared_and_stops_nobody_else() {
    for host in places() {
        let cart = "shop/services/cart.yaml";
        let index = "kind: Location\nspec: {targets: [./services/cart.yaml]}\n---\n";
        let shop = [index.to_owned(), component("shop", "web")].concat();
        let checkouts = Checkouts::on(
            host,
            "broken",
            &[
                ("shop/catalog-info.yaml", &shop),
                (
                    cart,
                    &[component("cart", "web"), component("till", "web")].concat(),
                ),
                ("pay/catalog-info.yaml", &component("pay", "web")),
                ("old/catalog-info.yaml", &component("old", "web")),
            ],
        )
        .await;
        let setting = json!({"deployment": "acme"});
        let mut source = checkouts.source(setting.clone());
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["cart", "old", "pay", "shop", "till"]);

        // Two entries of one file, one of them after the mistake; a change and a removal elsewhere;
        // and somebody else who claims the entity that cannot be read.
        checkouts.write(
            cart,
            &format!("{}kind: [\n---\n", component("cart", "money")),
        );
        checkouts.write("pay/catalog-info.yaml", &component("pay", "money"));
        checkouts.empty("old");
        checkouts.write("evil/catalog-info.yaml", &component("till", "mallory"));
        for _ in 0..2 {
            let sent = resync(&mut source, COMPONENTS).await;
            assert_eq!(sent.names(), ["cart", "pay", "shop", "till"]);
            let owner = |name| {
                sent.records[&format!("acme:component:default/{name}")]["spec"]["owner"].clone()
            };
            assert_eq!(
                (owner("cart"), owner("pay")),
                ("money".into(), "money".into())
            );
            assert_eq!(owner("till"), "web");
            // Complete, so `old` goes, and `partial`, because the error names the file.
            assert_eq!((sent.closed.len(), &sent.failed), (1, &None));
            assert!(sent.reasons[0].contains(cart), "{:?}", sent.reasons);
            assert!(
                sent.logs
                    .join("\n")
                    .contains(&format!("belongs to {}", checkouts.repo("shop"))),
                "{sent:?}"
            );
        }

        // A mistake in the file that names the others hides nothing either.
        checkouts.empty("evil");
        checkouts.write("shop/catalog-info.yaml", "kind: [\n");
        checkouts.write(
            cart,
            &[component("cart", "money"), component("till", "ops")].concat(),
        );
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["cart", "pay", "shop", "till"]);
        // The files it named are still read, so an edit of theirs arrives.
        let till = &sent.records["acme:component:default/till"];
        assert_eq!(till["spec"]["owner"], "ops");

        // Repaired, without `till`.
        checkouts.write("shop/catalog-info.yaml", &shop);
        checkouts.write(cart, &component("cart", "web"));
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["cart", "pay", "shop"]);
        assert!(sent.closed.len() == 1 && sent.reasons.is_empty());

        // After a restart with what the portal kept, removals still arrive while it is broken.
        checkouts.write(cart, "kind: [\n");
        let mut again = restarted(&checkouts, &setting, &sent);
        let sent = resync(&mut again, COMPONENTS).await;
        assert_eq!(sent.names(), ["cart", "pay", "shop"]);
        checkouts.empty("pay");
        let sent = resync(&mut again, COMPONENTS).await;
        assert_eq!((sent.names(), sent.closed.len()), (vec!["cart", "shop"], 1));
        checkouts.write("pay/catalog-info.yaml", &component("pay", "web"));

        // Without it, the connector does not know what the file declared. Until it is repaired the
        // portal is not told that the read is complete, and so removes nothing.
        let mut restarted = checkouts.source(setting.clone());
        let sent = resync(&mut restarted, COMPONENTS).await;
        // The file is one of shop, which can still update its own. But it could declare pay too.
        assert_eq!(sent.names(), ["shop"]);
        assert!(sent.closed.is_empty() && sent.reasons[0].contains(cart));
        // A file that is named and not there could be a misspelled one, so nothing else changes.
        std::fs::remove_file(checkouts.0.join(cart)).unwrap();
        for source in [&mut restarted, &mut checkouts.source(setting)] {
            let sent = resync(source, COMPONENTS).await;
            assert_eq!((sent.names(), sent.closed.len()), (vec!["shop"], 0));
        }
        checkouts.write(cart, &component("cart", "web"));
        let sent = resync(&mut restarted, COMPONENTS).await;
        assert_eq!(sent.names(), ["cart", "pay", "shop"]);
        assert_eq!(sent.closed.len(), 1);
    }
}

#[tokio::test]
async fn a_refused_entry_keeps_its_last_version_and_holds_up_no_membership() {
    let org = [group("web"), user("ana", "web"), component("wiki", "web")].concat();
    let checkouts = Checkouts::new("refused", &[("org/catalog-info.yaml", &org)]);
    let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
    let mut source = checkouts.source(setting.clone());
    assert_eq!(resync(&mut source, ALL).await.closed.len(), 3);
    // A component without an owner, and a target that is never followed.
    let far = "kind: Location\nspec: {target: 'https://git.example/org.yaml'}\n---\n";
    let wiki = component("wiki", "web").replace("owner: web", "");
    let now = [far.into(), group("web"), user("bo", "web"), wiki].concat();
    checkouts.write("org/catalog-info.yaml", &now);
    let sent = resync(&mut source, ALL).await;
    assert_eq!(sent.names(), ["wiki", "web", "bo"]);
    assert_eq!((sent.closed.len(), sent.reasons.len()), (3, 1), "{sent:?}");
    // Not after a restart either.
    let sent = resync(&mut checkouts.source(setting), ALL).await;
    assert_eq!(sent.names(), ["web", "bo"]);
    assert_eq!(sent.closed, ["backstage-group", "backstage-user"]);
}

#[tokio::test]
async fn a_slip_in_a_kind_a_name_or_a_pattern_removes_nothing() {
    let index = "kind: Location\nspec: {target: 'more/*.yaml'}\n";
    let good = [
        component("web", "web"),
        component("api", "web"),
        index.into(),
    ]
    .concat();
    let checkouts = Checkouts::new(
        "slips",
        &[
            ("web/catalog-info.yaml", &good),
            ("web/more/job.yaml", &component("job", "web")),
        ],
    );
    let setting = json!({"deployment": "acme"});
    let mut source = checkouts.source(setting.clone());
    let mut sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["api", "job", "web"]);
    for (right, wrong) in [
        ("kind: Component", "kind: Componet"),
        ("kind: Component", "kind: component"),
        ("kind: Component\n", ""),
        ("name: web", "name: web service"),
        ("more/*.yaml", "more/{*.yaml"),
    ] {
        checkouts.write("web/catalog-info.yaml", &good.replacen(right, wrong, 1));
        // Also when the portal has restarted meanwhile.
        for mut source in [restarted(&checkouts, &setting, &sent), source] {
            let sent = resync(&mut source, COMPONENTS).await;
            assert_eq!(sent.names(), ["api", "job", "web"], "{wrong}: {sent:?}");
            assert!(!sent.reasons.is_empty(), "{wrong}");
        }
        checkouts.write("web/catalog-info.yaml", &good);
        source = checkouts.source(setting.clone());
        sent = resync(&mut source, COMPONENTS).await;
        assert!(sent.reasons.is_empty(), "{sent:?}");
    }
    // Another kind is no slip, and a component that was renamed is gone.
    let other = good.replacen("kind: Component", "kind: Template", 1);
    checkouts.write(
        "web/catalog-info.yaml",
        &other.replace("name: api", "name: apis"),
    );
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["apis", "job"]);
    assert_eq!((sent.closed.len(), sent.reasons.len()), (1, 0));
}

#[tokio::test]
async fn a_checkout_that_disappears_removes_nothing_until_it_is_empty() {
    let site = [component("web", "ops"), component("site", "ops")].concat();
    let checkouts = Checkouts::new(
        "vanished",
        &[
            ("web/catalog-info.yaml", &site),
            ("pay/catalog-info.yaml", &component("pay", "ops")),
        ],
    );
    let setting = json!({"deployment": "acme"});
    let mut source = checkouts.source(setting.clone());
    let mut sent = resync(&mut source, COMPONENTS).await;
    let away = checkouts.0.with_extension("away");
    std::fs::rename(checkouts.0.join("web"), &away).unwrap();
    // Nobody else may take one of its entities meanwhile, also after a restart.
    let taken = [component("pay", "ops"), component("web", "mallory")].concat();
    checkouts.write("pay/catalog-info.yaml", &taken);
    for mut source in [restarted(&checkouts, &setting, &sent), source] {
        sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["pay", "site", "web"], "{sent:?}");
        let owner = &sent.records["acme:component:default/web"]["spec"]["owner"];
        assert_eq!(owner, "ops");
        assert!(sent.reasons[0].contains("web is gone from `root`"));
    }
    // Back, and then under another name.
    let mut source = restarted(&checkouts, &setting, &sent);
    checkouts.write("pay/catalog-info.yaml", &component("pay", "ops"));
    std::fs::rename(&away, checkouts.0.join("web")).unwrap();
    assert!(resync(&mut source, COMPONENTS).await.reasons.is_empty());
    std::fs::rename(checkouts.0.join("web"), checkouts.0.join("site")).unwrap();
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!((sent.names().len(), sent.reasons.len()), (3, 0), "{sent:?}");
    // Another setting says itself that the rest is to go.
    let mut other = checkouts.source(setting.clone());
    other.root = Some(checkouts.0.join("other"));
    checkouts.write("other/pay/catalog-info.yaml", &component("pay", "ops"));
    let kept = json!({"state": sent.kept.as_ref().unwrap()});
    seikika_connect::sdk::Source::welcome(&mut other, &kept);
    let gone = resync(&mut other, COMPONENTS).await;
    assert_eq!((gone.names(), gone.reasons.len()), (vec!["pay"], 0));
    checkouts.empty("site");
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!((sent.names(), sent.closed.len()), (vec!["pay"], 1));
    assert!(sent.reasons.is_empty(), "{sent:?}");
}

#[tokio::test]
async fn a_broken_file_keeps_the_documents_of_its_entities() {
    let api = "apiVersion: backstage.io/v1alpha1\nkind: API\nmetadata: {name: pay}\nspec: {type: \
               openapi, lifecycle: production, owner: web, definition: 'openapi: 3.1.0'}\n";
    let checkouts = Checkouts::new("documents", &[("web/catalog-info.yaml", api)]);
    let config = json!({"org": "acme", "root": checkouts.0, "documents": true,
                        "backstage": {"deployment": "acme"}});
    let mut source = GitFiles::from_config(&config).unwrap();
    let sent = resync(&mut source, &["document"]).await;
    assert_eq!((sent.records.len(), sent.closed.len()), (1, 1), "{sent:?}");
    checkouts.write("web/catalog-info.yaml", &format!("kind: [\n---\n{api}"));
    let sent = resync(&mut source, &["document"]).await;
    assert!(
        sent.closed.is_empty() && !sent.reasons.is_empty(),
        "{sent:?}"
    );
    // Nor when a name or a kind has a slip.
    for (right, wrong) in [("name: pay", "name: my pay"), ("kind: API\n", "")] {
        checkouts.write("web/catalog-info.yaml", &api.replace(right, wrong));
        let sent = resync(&mut source, &["document"]).await;
        assert!(sent.closed.is_empty(), "{wrong}: {sent:?}");
    }
    // Nor when the whole checkout is gone.
    checkouts.write("web/catalog-info.yaml", api);
    assert_eq!(resync(&mut source, &["document"]).await.closed.len(), 1);
    checkouts.write("pay/catalog-info.yaml", &component("pay", "web"));
    std::fs::remove_dir_all(checkouts.0.join("web")).unwrap();
    assert!(resync(&mut source, &["document"]).await.closed.is_empty());
}

/// A directory that may not be listed says nothing about what is in it.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_that_cannot_be_listed_removes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let site = component("site", "web").replace(
        "metadata: {",
        "metadata: {annotations: {backstage.io/techdocs-ref: 'dir:.'}, ",
    );
    let checkouts = Checkouts::new(
        "unlisted",
        &[
            ("web/apps/site/catalog-info.yaml", site.as_str()),
            ("web/apps/site/docs/index.md", "# Site"),
        ],
    );
    let config = json!({"org": "acme", "root": checkouts.0, "documents": true,
                        "paths": ["apps/*/catalog-info.yaml"],
                        "backstage": {"deployment": "acme"}});
    let mut source = GitFiles::from_config(&config).unwrap();
    let kinds = ["backstage-component", "document"];
    let sent = resync(&mut source, &kinds).await;
    assert_eq!((sent.records.len(), sent.closed.len()), (2, 2), "{sent:?}");
    for dir in ["web/apps/site/docs", "web/apps/site", "web/apps"] {
        let dir = checkouts.0.join(dir);
        let mode = |mode| std::fs::set_permissions(&dir, PermissionsExt::from_mode(mode)).unwrap();
        mode(0o000);
        // The administrator may list every directory.
        let refused = std::fs::read_dir(&dir).is_err();
        let sent = resync(&mut source, &kinds).await;
        mode(0o755);
        if refused {
            let sends = |what: &str| sent.records.keys().any(|id| id.contains(what));
            let ends = |kind: &str| sent.closed.iter().any(|closed| closed == kind);
            assert!(sends("site") || !ends(kinds[0]), "{sent:?}");
            assert!(sends("index.md") || !ends(kinds[1]), "{sent:?}");
            assert!(!sent.reasons.is_empty(), "{sent:?}");
        }
    }
    assert_eq!(resync(&mut source, &kinds).await.closed.len(), 2);
}

/// A pattern that is wrong may stand for any file, so nobody leaves a group because of it.
#[tokio::test]
async fn a_target_that_is_not_followed_keeps_the_last_membership() {
    let index = "kind: Location\nspec: {target: 'people/*.yaml'}\n---\n";
    let good = [index, &group("web")].concat();
    let checkouts = Checkouts::new(
        "org-pattern",
        &[
            ("org/catalog-info.yaml", &good),
            ("org/people/ana.yaml", &user("ana", "web")),
        ],
    );
    let mut source = checkouts.source(json!({"deployment": "acme", "orgFrom": ["org"]}));
    assert_eq!(resync(&mut source, ALL).await.names(), ["web", "ana"]);
    checkouts.write("org/catalog-info.yaml", &good.replace("*.yaml", "{*.yaml"));
    let sent = resync(&mut source, ALL).await;
    assert_eq!(sent.names(), ["web", "ana"], "{sent:?}");
    let logs = sent.logs.join("\n");
    assert!(
        logs.contains("groups and users stay as they were"),
        "{logs}"
    );
}

#[tokio::test]
async fn a_kind_that_was_never_right_is_said() {
    let kinds = ["Componet", "component", "Template", "App", "Compass"];
    let docs = kinds.map(|k| component("a", "web").replace("Component", k));
    let text = [docs.concat(), component("b", "web")].concat();
    let checkouts = Checkouts::new("never-right", &[("web/catalog-info.yaml", &text)]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!((sent.names(), sent.closed.len()), (vec!["b"], 1));
    let said = |kind: &str| {
        format!("web/catalog-info.yaml: kind \"{kind}\" is not read, but Component is")
    };
    assert_eq!(sent.reasons, [said("Componet"), said("component")]);
}

#[tokio::test]
async fn only_so_many_names_without_a_file_are_said() {
    let targets: Vec<_> = (0..300).map(|n| format!("gone-{n}.yaml")).collect();
    let index = json!({"kind": "Location", "spec": {"targets": targets}}).to_string();
    let text = format!("{index}\n---\n{}", component("a", "web"));
    let checkouts = Checkouts::new("many-gone", &[("web/catalog-info.yaml", &text)]);
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    let said = sent.logs.iter().filter(|l| l.contains("no such file"));
    assert_eq!(said.count(), 100);
}

#[tokio::test]
async fn a_broken_component_file_beside_the_groups_delays_no_removal() {
    for host in places() {
        let index = "kind: Location\nspec: {targets: [./web.yaml, ./pay.yaml, ./ana.yaml]}\n";
        let checkouts = Checkouts::on(
            host,
            "one-repo",
            &[
                ("org/catalog-info.yaml", index),
                ("org/web.yaml", &component("web", "web")),
                ("org/pay.yaml", &component("pay", "web")),
                ("org/ana.yaml", &user("ana", "web")),
                ("org/org.yaml", &[group("web"), user("bo", "web")].concat()),
            ],
        )
        .await;
        let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
        let mut source = checkouts.source(setting);
        source.paths.push("org.yaml".into());
        let sent = resync(&mut source, ALL).await;
        assert_eq!(sent.names(), ["pay", "web", "web", "ana", "bo"]);

        // Bo leaves while `web` has a mistake. The file of `pay` is gone too, but it is still named, so
        // `pay` stays, as in Backstage.
        checkouts.write("org/web.yaml", "kind: [\n");
        checkouts.write("org/org.yaml", &group("web"));
        std::fs::remove_file(checkouts.0.join("org/pay.yaml")).unwrap();
        for _ in 0..2 {
            let sent = resync(&mut source, ALL).await;
            assert_eq!(sent.names(), ["pay", "web", "web", "ana"], "{sent:?}");
            assert_eq!((sent.closed.len(), sent.reasons.len()), (3, 2));
        }
        checkouts.write("org/catalog-info.yaml", &index.replace(" ./pay.yaml,", ""));
        let sent = resync(&mut source, ALL).await;
        assert_eq!(sent.names(), ["web", "web", "ana"], "{sent:?}");
        // A broken index says nothing of people whose files are there, so somebody can still leave.
        checkouts.write("org/org.yaml", &[group("web"), user("cy", "web")].concat());
        assert!(resync(&mut source, ALL).await.names().contains(&"cy"));
        checkouts.write("org/catalog-info.yaml", "kind: [\n");
        checkouts.write("org/org.yaml", &group("web"));
        let sent = resync(&mut source, ALL).await;
        assert_eq!(sent.names(), ["web", "web", "ana"], "{sent:?}");
        checkouts.write("org/catalog-info.yaml", index);
        // The file of a person may not disappear unnoticed, and a broken index may have named one.
        for (path, text) in [("org/ana.yaml", ""), ("org/catalog-info.yaml", "kind: [\n")] {
            match text {
                "" => std::fs::remove_file(checkouts.0.join(path)).unwrap(),
                _ => checkouts.write(path, text),
            }
            let sent = resync(&mut source, ALL).await;
            assert_eq!(sent.names(), ["web", "web", "ana"], "{sent:?}");
            assert!(sent.logs.join("\n").contains("groups and users stay"));
        }
    }
}

#[tokio::test]
async fn a_broken_organization_file_keeps_only_groups_and_users() {
    let org = [
        group("web"),
        user("ana", "web"),
        component("wiki", "user:ana"),
    ]
    .concat();
    let checkouts = Checkouts::new(
        "org-broken",
        &[
            ("org/catalog-info.yaml", &org),
            ("pay/catalog-info.yaml", &component("pay", "user:ana")),
        ],
    );
    let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
    let mut source = checkouts.source(setting.clone());
    assert_eq!(resync(&mut source, ALL).await.closed.len(), 3);
    // Ana is gone from the part that can be read, which proves nothing.
    checkouts.write(
        "org/catalog-info.yaml",
        &format!("{}kind: [\n", group("web")),
    );
    let edited = component("pay", "user:ana").replace("production", "deprecated");
    checkouts.write("pay/catalog-info.yaml", &edited);
    let sent = resync(&mut source, ALL).await;
    assert_eq!(sent.names(), ["pay", "wiki", "web", "ana"], "{sent:?}");
    let pay = &sent.records["acme:component:default/pay"];
    assert_eq!(pay["spec"]["lifecycle"], "deprecated");
    let owner = pay["relations"].as_array().unwrap().iter();
    let owner = owner.clone().find(|r| r["type"] == "ownedBy").unwrap();
    assert_eq!(owner["target"]["login"], "ana@acme.example");
    assert_eq!((sent.closed.len(), &sent.failed), (3, &None));
    assert!(sent.reasons[0].contains("org/catalog-info.yaml"));
    let logs = sent.logs.join("\n");
    assert!(logs.contains("groups and users stay as they were"));

    // After a restart nobody's email is known, so what people own is left alone.
    let sent = resync(&mut checkouts.source(setting), ALL).await;
    assert!(sent.records.is_empty() && sent.closed.is_empty());
    assert!(sent.reasons[0].contains("org/catalog-info.yaml"));
}

#[tokio::test]
async fn a_name_without_a_file_and_a_second_declaration_are_said() {
    let index = "kind: Location\nspec: {targets: [./wbe.yaml]}\n---\n";
    let twice = [component("a", "first"), component("a", "last")].concat();
    let checkouts = Checkouts::new(
        "said",
        &[("web/catalog-info.yaml", &[index.into(), twice].concat())],
    );
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let sent = resync(&mut source, COMPONENTS).await;
    // The read is complete and `partial`, so a portal's alert fires and removals go on.
    assert_eq!((sent.closed.len(), sent.reasons.len()), (1, 2));
    assert!(sent.reasons[0].contains("wbe.yaml: no such file"));
    assert!(sent.reasons[1].contains("the last one is used"));
    let a = &sent.records["acme:component:default/a"];
    assert_eq!(a["spec"]["owner"], "last");
    assert_eq!(
        a["metadata"]["annotations"]["backstage.io/managed-by-location"],
        "file:web/catalog-info.yaml"
    );
    let logs = sent.logs.join("\n");
    assert!(
        logs.contains("more than once in web/catalog-info.yaml; the last one is used"),
        "{logs}"
    );
}

/// Backstage keeps them too, but there no other repository gains anything by declaring them.
#[tokio::test]
async fn a_misspelled_target_gives_what_its_file_declared_to_nobody() {
    for host in places() {
        let index = "kind: Location\nspec: {targets: [./cart.yaml, ./old.yaml, ./dead.yaml]}\n";
        let checkouts = Checkouts::on(
            host,
            "misspelled",
            &[
                ("shop/catalog-info.yaml", index),
                ("shop/cart.yaml", &component("cart", "web")),
                ("shop/old.yaml", &component("old", "web")),
            ],
        )
        .await;
        let setting = json!({"deployment": "acme"});
        let mut source = checkouts.source(setting.clone());
        let cart =
            |sent: &Sent| sent.records["acme:component:default/cart"]["spec"]["owner"].clone();
        // A target that never led anywhere holds up no removal, not even after a restart.
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!((sent.names(), sent.closed.len()), (vec!["cart", "old"], 1));
        let index = index.replace(" ./old.yaml,", "");
        checkouts.write("shop/catalog-info.yaml", &index);
        let mut source = restarted(&checkouts, &setting, &sent);
        let good = resync(&mut source, COMPONENTS).await;
        assert_eq!((good.names(), good.closed.len()), (vec!["cart"], 1));

        checkouts.write(
            "shop/catalog-info.yaml",
            &index.replace("cart.yaml", "crat.yaml"),
        );
        checkouts.write("evil/catalog-info.yaml", &component("cart", "mallory"));
        for _ in 0..2 {
            let sent = resync(&mut source, COMPONENTS).await;
            assert_eq!((cart(&sent), sent.closed.len()), ("web".into(), 1));
            let said = "shop/crat.yaml: no such file, but catalog-info.yaml names it";
            let said = said.replace("shop", &checkouts.repo("shop"));
            assert!(sent.reasons.contains(&said), "{sent:?}");
            source = restarted(&checkouts, &setting, &sent);
        }
        // The file is still there, so an edit of it arrives. Then it goes too.
        checkouts.write("shop/cart.yaml", &component("cart", "ops"));
        assert_eq!(cart(&resync(&mut source, COMPONENTS).await), "ops");
        std::fs::remove_file(checkouts.0.join("shop/cart.yaml")).unwrap();
        assert_eq!(cart(&resync(&mut source, COMPONENTS).await), "ops");

        // With other settings only the holder is known, so nobody gets it and nothing is removed.
        let other = json!({"deployment": "acme", "orgFrom": ["shop"]});
        let mut changed = restarted(&checkouts, &other, &good);
        let sent = resync(&mut changed, COMPONENTS).await;
        assert!(
            sent.names().is_empty() && sent.closed.is_empty(),
            "{sent:?}"
        );

        // One that names nothing at all is no different.
        checkouts.write("shop/cart.yaml", &component("cart", "ops"));
        for (right, wrong) in [
            ("spec: {", "spec: targets #"),
            ("targets:", "tagets:"),
            ("spec: {", "metadata: {"),
            ("kind: Location", "kind: Locaton"),
            ("./cart.yaml", "{file: ./cart.yaml}"),
        ] {
            checkouts.write("shop/catalog-info.yaml", &index.replace(right, wrong));
            let sent = resync(&mut source, COMPONENTS).await;
            assert_eq!((cart(&sent), sent.closed.len()), ("ops".into(), 1));
            assert!(sent.reasons.join("\n").contains("Location"), "{sent:?}");
        }

        // Corrected, while the other repository still claims it.
        checkouts.write("shop/cart.yaml", &component("cart", "web"));
        checkouts.write("shop/catalog-info.yaml", &index);
        for source in [&mut source, &mut changed] {
            let sent = resync(source, COMPONENTS).await;
            assert_eq!((cart(&sent), sent.closed.len()), ("web".into(), 1));
        }
    }
}

/// What is kept must not bring back access that was taken away.
#[tokio::test]
async fn a_restart_keeps_the_newest_membership_and_only_for_the_same_settings() {
    for host in places() {
        let org = [group("web"), user("ana", "web"), user("bo", "web")].concat();
        let checkouts = Checkouts::on(
            host,
            "org-restart",
            &[
                ("org/catalog-info.yaml", &org),
                ("web/catalog-info.yaml", &component("web", "user:ana")),
            ],
        )
        .await;
        let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
        let mut source = checkouts.source(setting.clone());
        assert_eq!(
            resync(&mut source, ALL).await.names(),
            ["web", "web", "ana", "bo"]
        );
        // Bo leaves while a component's file is broken. That read is `partial`, and kept as well.
        checkouts.write("web/catalog-info.yaml", "kind: [\n");
        let org = [group("web"), user("ana", "web")].concat();
        checkouts.write("org/catalog-info.yaml", &org);
        let sent = resync(&mut source, ALL).await;
        assert_eq!(
            (sent.names(), sent.reasons.len()),
            (vec!["web", "web", "ana"], 1)
        );
        // Now the organization's file breaks too, and the connector starts again.
        checkouts.write("org/catalog-info.yaml", "kind: [\n");
        let again = resync(&mut restarted(&checkouts, &setting, &sent), ALL).await;
        assert_eq!(
            (again.names(), again.closed.len()),
            (vec!["web", "web", "ana"], 3)
        );

        // A repository that is no longer trusted does not get its groups back, nor does a broken text
        // stop the connector.
        checkouts.write(
            "new/catalog-info.yaml",
            &[group("new"), user("cy", "new")].concat(),
        );
        let other = json!({"deployment": "acme", "orgFrom": ["new"]});
        let changed = resync(&mut restarted(&checkouts, &other, &sent), ORG).await;
        assert_eq!(changed.names(), ["new", "cy"]);
        for kept in ["", "?", "H4sI"] {
            let sent = Sent {
                kept: Some(kept.into()),
                ..Sent::default()
            };
            let sent = resync(&mut restarted(&checkouts, &setting, &sent), ALL).await;
            assert!(
                sent.records.is_empty() && sent.closed.is_empty(),
                "{sent:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_restart_while_a_file_is_broken_gives_its_entities_to_nobody() {
    for host in places() {
        let checkouts = Checkouts::on(
            host,
            "holder",
            &[
                ("pay/catalog-info.yaml", &component("pay", "platform")),
                ("web/catalog-info.yaml", &component("web", "platform")),
            ],
        )
        .await;
        let setting = json!({"deployment": "acme"});
        let id = "acme:component:default/pay";
        let first = resync(&mut checkouts.source(setting.clone()), COMPONENTS).await;
        checkouts.write("pay/catalog-info.yaml", "kind: [\n");
        checkouts.write("other/catalog-info.yaml", &component("pay", "other"));

        // The last version is known, so it is sent again.
        let sent = resync(&mut restarted(&checkouts, &setting, &first), COMPONENTS).await;
        assert_eq!(sent.records[id]["spec"]["owner"], "platform");

        // After a change of the settings it is not. The portal keeps its own copy, because the read is
        // not complete, over a second read and a second restart.
        let mut source = checkouts.source(setting.clone());
        source.paths.push("more.yaml".into());
        {
            use seikika_connect::sdk::Source as _;
            source.welcome(&json!({"state": first.kept.as_ref().unwrap()}));
        }
        for _ in 0..2 {
            let sent = resync(&mut source, COMPONENTS).await;
            assert_eq!((sent.names(), sent.closed.len()), (vec!["web"], 0));
            assert!(
                sent.logs
                    .join("\n")
                    .contains(&format!("belongs to {}", checkouts.repo("pay"))),
                "{sent:?}"
            );
            source = restarted(&checkouts, &setting, &sent);
        }
        // Repaired, it is still the first repository's.
        checkouts.write("pay/catalog-info.yaml", &component("pay", "platform"));
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.records[id]["spec"]["owner"], "platform");

        // An entity that its repository gives up moves, also when that has another broken entry.
        let ledger = component("ledger", "platform");
        let refused = component("refused", "x").replace("owner: x", "");
        checkouts.write("pay/catalog-info.yaml", &(ledger + &refused));
        let sent = resync(&mut restarted(&checkouts, &setting, &sent), COMPONENTS).await;
        assert_eq!(sent.records[id]["spec"]["owner"], "other");
    }
}

/// Two servers can hold repositories of one name.
#[tokio::test]
async fn what_was_kept_of_another_host_or_choice_of_repositories_names_only_holders() {
    let checkouts = Checkouts::on(
        Some("gitlab"),
        "moved",
        &[("pay/catalog-info.yaml", &component("pay", "platform"))],
    )
    .await;
    let setting = json!({"deployment": "acme"});
    let sent = resync(&mut checkouts.source(setting.clone()), COMPONENTS).await;
    let kept = sent.kept.unwrap();
    let url = checkouts.1.as_ref().unwrap().1.as_str();
    for (more, same) in [
        (json!({}), true),
        (json!({"token": "another"}), true),
        (json!({"skipRepos": ["old"]}), false),
        (json!({"groups": ["acme"]}), false),
    ] {
        let mut given = json!({"backstage": setting});
        given
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let source = source_on("gitlab", url, given);
        let state = State::restore(&source, source.backstage.as_ref().unwrap(), &kept);
        assert_eq!(state.known["component:default/pay"], "pay");
        assert_eq!(state.last.is_some(), same, "{more}");
    }
    let elsewhere = source_on(
        "gitlab",
        "https://git.example",
        json!({"backstage": setting}),
    );
    let config = elsewhere.backstage.as_ref().unwrap();
    assert!(State::restore(&elsewhere, config, &kept).last.is_none());
}

#[tokio::test]
async fn a_catalog_too_long_to_keep_still_names_its_repositories() {
    // Text that hardly compresses.
    let mut seed = 1_u64;
    let noise: String = std::iter::repeat_with(|| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        format!("{seed:016x}")
    })
    .take((9 << 20) / 16)
    .collect();
    let checkouts = Checkouts::new("too-long", &[]);
    let source = checkouts.source(json!({"deployment": "acme"}));
    let config = source.backstage.as_ref().unwrap();
    let doc = json!({"kind": "Component", "metadata": {"name": "pay"}, "spec": noise});
    let catalog = Catalog {
        entities: vec![Entity {
            reference: EntityRef::of(&doc).unwrap(),
            repo: "pay".into(),
            path: "catalog-info.yaml".into(),
            doc,
        }],
        ..Catalog::default()
    };
    let state = State {
        known: catalog.holders(),
        ..State::default()
    };
    let text = kept::keep(&source, config, &catalog, &state);
    assert!(!text.is_empty() && text.len() < 1000, "{}", text.len());
    let state = State::restore(&source, config, &text);
    assert_eq!(state.known["component:default/pay"], "pay");
    assert!(state.last.is_none());
}

#[tokio::test]
async fn a_second_repository_cannot_take_an_entity_over() {
    for host in places() {
        let api = "apiVersion: backstage.io/v1alpha1\nkind: API\nmetadata: {name: pay}\nspec: {type: \
               openapi, lifecycle: production, owner: platform, definition: x}\n---\n";
        let checkouts = Checkouts::on(
            host,
            "conflict",
            &[(
                "payments/catalog-info.yaml",
                &[component("payments", "platform"), api.into()].concat(),
            )],
        )
        .await;
        let setting = json!({"deployment": "acme"});
        let id = "acme:component:default/payments";
        let mut source = checkouts.source(setting.clone());
        assert_eq!(
            resync(&mut source, COMPONENTS).await.records[id]["repo"],
            checkouts.repo("payments")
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
        assert!(sent.logs[0].contains(&format!(
            "aaa/catalog-info.yaml, {}/catalog-info.yaml",
            checkouts.repo("payments")
        )));
        // A portal's alert fires, and what is removed is still removed.
        assert!(sent.reasons[0].contains(&format!(
            "{}/catalog-info.yaml is used",
            checkouts.repo("payments")
        )));
        assert_eq!((sent.closed.len(), sent.reasons.len()), (1, 1));

        // A restart changes nothing.
        let again = resync(&mut restarted(&checkouts, &setting, &sent), COMPONENTS).await;
        assert_eq!(again.records[id]["spec"]["owner"], "platform");

        // A connector that has not seen the entity before uses neither, and says so.
        let mut restarted = checkouts.source(setting);
        let sent = resync(&mut restarted, COMPONENTS).await;
        let ids: Vec<&String> = sent.records.keys().collect();
        assert_eq!(ids, ["acme:component:default/mine"]);
        assert_eq!(sent.failed, None);
        assert!(sent.logs[0].contains("left out"), "{:?}", sent.logs);
    }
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

#[tokio::test]
async fn a_missing_separator_does_not_replace_the_first_entity() {
    let cart = component("cart", "x");
    let checkouts = Checkouts::new(
        "separator",
        &[
            ("web/catalog-info.yaml", &cart),
            ("api/catalog-info.yaml", &component("api", "x")),
        ],
    );
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let first = resync(&mut source, COMPONENTS).await;
    assert_eq!(first.names(), ["api", "cart"]);
    // Without the `---`, the second entity's keys repeat the first one's.
    let joined = [cart.replace("---\n", ""), component("till", "x")].concat();
    checkouts.write("web/catalog-info.yaml", &joined);
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.records, first.records);
    let logs = sent.logs.join("\n");
    for said in [
        "web/catalog-info.yaml: not valid YAML",
        "duplicate entry",
        "`---`",
    ] {
        assert!(logs.contains(said), "{said}: {logs}");
    }
    checkouts.write(
        "web/catalog-info.yaml",
        &[cart, component("till", "x")].concat(),
    );
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["api", "cart", "till"]);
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
async fn a_repository_without_a_descriptor_file_is_named_until_it_has_one() {
    let web = component("web", "group:x");
    let checkouts = Checkouts::new(
        "without",
        &[
            ("web/catalog-info.yaml", web.as_str()),
            ("api/services/a/catalog-info.yaml", web.as_str()),
            ("docs/README.md", ""),
        ],
    );
    let mut source = checkouts.source(json!({"deployment": "acme"}));
    let without = async |source: &mut GitFiles| {
        let mut logs = resync(source, COMPONENTS).await.logs;
        logs.retain(|l| l.contains("none of the files in `paths`"));
        logs
    };
    let said = without(&mut source).await;
    assert!(said[0].contains("2 of 3 repositories"), "{said:?}");
    assert!(said[0].ends_with("(catalog-info.yaml): api, docs"));
    assert!(without(&mut source).await.is_empty(), "said once");
    checkouts.write("docs/catalog-info.yaml", &component("docs", "group:x"));
    let said = without(&mut source).await;
    assert!(said[0].ends_with(": api"), "{said:?}");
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
    assert!(sent.logs[0].ends_with(": web"), "{:?}", sent.logs);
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

#[tokio::test]
async fn a_cold_partial_read_cannot_establish_a_competing_holder() {
    let first = "original/catalog-info.yaml";
    let other = "other/catalog-info.yaml";
    let setting = json!({"deployment": "acme", "orgFrom": ["org"]});
    let checkouts = Checkouts::new(
        "cold-holder",
        &[
            ("org/catalog-info.yaml", &group("platform")),
            (first, "kind: [\n"),
            (other, &component("Pay", "other")),
        ],
    );
    let mut source = checkouts.source(setting.clone());
    // The portal can discard the entire cursor. The first command may ask only for groups.
    let org = resync(&mut source, ORG).await;
    assert_eq!(org.names(), ["platform"]);
    let name = "component:default/pay";
    for _ in 0..2 {
        let sent = resync(&mut source, COMPONENTS).await;
        assert!(
            sent.records.is_empty() && sent.closed.is_empty(),
            "{sent:?}"
        );
        assert!(sent.reasons[0].contains(first));
        assert!(!source.state.known.contains_key(name));
        source = restarted(&checkouts, &setting, &sent);
        assert!(!source.state.known.contains_key(name));
    }
    checkouts.write(first, &component("pay", "platform"));
    let repaired = resync(&mut source, COMPONENTS).await;
    assert!(repaired.records.is_empty());
    assert!(repaired.logs.join("\n").contains("left out"));
    let mut again = restarted(&checkouts, &setting, &repaired);
    assert!(resync(&mut again, COMPONENTS).await.records.is_empty());
    // Reading both declarations successfully did not establish either holder.
    checkouts.write(first, "kind: Location\nspec: {target: ./unreadable.yaml}\n");
    assert!(resync(&mut again, COMPONENTS).await.records.is_empty());
    checkouts.write("original/unreadable.yaml", "kind: [\n");
    assert!(resync(&mut again, COMPONENTS).await.records.is_empty());
    checkouts.write(first, &component("pay", "platform"));
    checkouts.write(other, &component("different", "other"));
    let resolved = resync(&mut again, COMPONENTS).await;
    assert_eq!(
        resolved.records["acme:component:default/pay"]["spec"]["owner"],
        "platform"
    );
    assert_eq!(resolved.closed.len(), 1);
}

/// A new process on a portal that has none of its records.
fn started(checkouts: &Checkouts, setting: &Value) -> GitFiles {
    use seikika_connect::sdk::Source as _;
    let mut source = checkouts.source(setting.clone());
    source.welcome(&json!({"new": true}));
    source
}

#[tokio::test]
async fn a_new_portal_shows_what_can_be_read_and_lets_nobody_keep_a_disputed_claim() {
    let file = "first/catalog-info.yaml";
    let index = "kind: Location\nspec: {target: ./pay.yaml}\n---\n";
    let setting = json!({"deployment": "acme"});
    // The first repository cannot be read, or names a file that is not there.
    for (name, bad, is_complete) in [("new-broken", "kind: [\n", 0), ("new-missing", index, 1)] {
        let checkouts = Checkouts::new(
            name,
            &[
                (file, bad),
                ("other/catalog-info.yaml", &component("pay", "other")),
                ("web/catalog-info.yaml", &component("web", "platform")),
            ],
        );
        let mut source = started(&checkouts, &setting);
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["pay", "web"]);
        assert_eq!(sent.closed.len(), is_complete);
        // A repository that comes later is read too, also after a restart.
        checkouts.write("late/catalog-info.yaml", &component("late", "platform"));
        let mut source = restarted(&checkouts, &setting, &sent);
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["late", "pay", "web"]);
        // One that could be read all along takes nothing from the first that was read.
        checkouts.write("late/catalog-info.yaml", &component("web", "late"));
        let sent = resync(&mut source, COMPONENTS).await;
        let owner = |sent: &Sent, name| {
            sent.records[&format!("acme:component:default/{name}")]["spec"]["owner"].clone()
        };
        assert_eq!(owner(&sent, "web"), "platform");
        // Repaired, the first repository declares it too, so neither has it.
        checkouts.write(file, &[index, &component("pay", "platform")].concat());
        checkouts.write("first/pay.yaml", "");
        let mut source = restarted(&checkouts, &setting, &sent);
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!((sent.names(), sent.closed.len()), (vec!["web"], 1));
        assert!(sent.logs.join("\n").contains("left out"), "{sent:?}");
        // Not while the first is broken again either, though others go on.
        checkouts.write(file, "kind: [\n");
        checkouts.write("late/catalog-info.yaml", &component("late", "platform"));
        let mut source = restarted(&checkouts, &setting, &sent);
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["late", "web"]);
        // Until only one declares it.
        checkouts.write(file, &component("pay", "platform"));
        checkouts.write("other/catalog-info.yaml", &component("other", "other"));
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(sent.names(), ["late", "other", "pay", "web"]);
        assert_eq!(owner(&sent, "pay"), "platform");
        // From then on it is the first one's, whatever breaks.
        checkouts.write(file, "kind: [\n");
        checkouts.write("other/catalog-info.yaml", &component("pay", "other"));
        let sent = resync(&mut source, COMPONENTS).await;
        assert_eq!(owner(&sent, "pay"), "platform");
    }
}

/// Two repositories declare one name, and at that very look another file of its holder is broken.
#[tokio::test]
async fn a_disputed_name_is_not_kept_for_a_repository_that_breaks_again() {
    let (first, other) = ("first/catalog-info.yaml", "other/catalog-info.yaml");
    let index = "kind: Location\nspec: {target: ./more.yaml}\n---\n";
    let setting = json!({"deployment": "acme"});
    let checkouts = Checkouts::new(
        "disputed-broken",
        &[(first, "kind: [\n"), (other, &component("pay", "other"))],
    );
    let mut source = started(&checkouts, &setting);
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["pay"]);
    checkouts.write(first, &component("pay", "first"));
    checkouts.write(other, &[index, &component("pay", "other")].concat());
    checkouts.write("other/more.yaml", "kind: [\n");
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), [""; 0], "{sent:?}");
    checkouts.write("other/more.yaml", &component("more", "other"));
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["more"], "{sent:?}");
}

#[tokio::test]
async fn a_file_that_breaks_later_keeps_its_say_on_new_names_only() {
    let first = "first/catalog-info.yaml";
    let other = "other/catalog-info.yaml";
    let setting = json!({"deployment": "acme"});
    let checkouts = Checkouts::new(
        "later-broken",
        &[
            (first, &component("pay", "first")),
            (other, &component("shop", "other")),
        ],
    );
    let mut source = started(&checkouts, &setting);
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["pay", "shop"]);
    // While the first cannot be read, the other takes a name that nobody has.
    checkouts.write(first, "kind: [\n");
    let both = |name| [component("shop", "other"), component(name, "other")].concat();
    checkouts.write(other, &both("cart"));
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!(sent.names(), ["cart", "pay", "shop"]);
    // Repaired, the first declares that one and one that the other had before it broke.
    let mut source = restarted(&checkouts, &setting, &sent);
    let all = ["pay", "cart", "shop"].map(|name| component(name, "first"));
    checkouts.write(first, &all.concat());
    let sent = resync(&mut source, COMPONENTS).await;
    assert_eq!((sent.names(), sent.closed.len()), (vec!["pay", "shop"], 1));
    let shop = &sent.records["acme:component:default/shop"];
    assert_eq!(shop["spec"]["owner"], "other");
    // One that could be read meanwhile and says nothing of a name has no say on it later.
    checkouts.write(first, "kind: [\n");
    checkouts.write(other, &both("till"));
    assert_eq!(
        resync(&mut source, COMPONENTS).await.names(),
        ["pay", "shop", "till"]
    );
    checkouts.write(first, &component("pay", "first"));
    resync(&mut source, COMPONENTS).await;
    checkouts.write(
        first,
        &[component("pay", "first"), component("till", "first")].concat(),
    );
    let sent = resync(&mut source, COMPONENTS).await;
    let till = &sent.records["acme:component:default/till"];
    assert_eq!(till["spec"]["owner"], "other");
}
