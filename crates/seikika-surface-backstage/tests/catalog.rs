//! The Backstage surface behind `seikika serve`, over the Backstage package's three deployments
//! (packages/backstage/tests): what `@backstage/catalog-client` asks, answered from `/v1` as the
//! caller. scripts/backstage-acceptance.sh holds the same portal to Backstage's own client and
//! validators.

use seikika_authz::{Authorizer, Tuple};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SURFACE: &str = env!("CARGO_BIN_EXE_seikika-surface-backstage");

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/backstage/tests")
}

struct Portal {
    url: String,
    http: reqwest::Client,
}

impl Portal {
    async fn start() -> Portal {
        Portal::start_with(|_| {}, None).await
    }

    async fn start_with(
        edit: impl FnOnce(&mut Value),
        permissions: Option<Arc<dyn Authorizer>>,
    ) -> Portal {
        let root = portal();
        let mut src = seikika_model::load::load(&root).unwrap();
        for c in src.document["connectors"].as_array_mut().unwrap() {
            c["runtime"] = json!("remote");
        }
        src.document["surfaces"] = json!([{"name": "backstage", "package": SURFACE,
            "config": {"origin": "acme-portal", "maxAge": 600}}]);
        edit(&mut src.document);
        let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let store = Arc::new(seikika_store::SharedMem(Mutex::new(
            seikika_store::MemStore::new(),
        )));
        let config = seikika_api::Config {
            debounce: Duration::from_millis(20),
            ..Default::default()
        };
        let authn = seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
            None,
        );
        let state = seikika_api::app_state_with(
            m.unwrap(),
            &src.document,
            store,
            None,
            config,
            authn,
            permissions,
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(seikika_api::serve(state, listener));
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-seikika-user", "ada".parse().unwrap());
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .unwrap();
        let p = Portal { url, http };
        let (batches, _) = seikika_store::read_fixtures(&root).unwrap();
        let mut last = 0;
        for (connector, batch) in &batches {
            let r = p
                .http
                .post(format!("{}/v1/ingest", p.url))
                .header("x-seikika-connector", connector)
                .body(serde_json::to_string(batch).unwrap())
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 202, "{}", r.text().await.unwrap());
            last = r.json::<Value>().await.unwrap()["input_version"]
                .as_u64()
                .unwrap();
        }
        p.wait(last).await;
        for _ in 0..200 {
            let r = p.http.get(p.catalog("/entities?limit=1")).send().await;
            if r.is_ok_and(|r| r.status() == 200) {
                return p;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the backstage surface did not become ready");
    }

    async fn wait(&self, version: u64) {
        let r = self
            .http
            .get(format!("{}/v1/snapshot?min_snapshot={version}", self.url))
            .header("x-seikika-user", "push")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
    }

    fn catalog(&self, path: &str) -> String {
        format!("{}/x/backstage/api/catalog{path}", self.url)
    }

    async fn get(&self, path: &str) -> Value {
        self.get_as("ada", path).await
    }

    async fn get_as(&self, user: &str, path: &str) -> Value {
        let request = self.http.get(self.catalog(path));
        let r = request.header("x-seikika-user", user).send().await.unwrap();
        // The status and the endpoint, not the path: a path can carry an entity's uid.
        let endpoint = path.split(['?', '/']).nth(1).unwrap_or_default();
        assert_eq!(r.status(), 200, "GET /{endpoint}");
        r.json().await.unwrap()
    }
}

fn refs(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{}:{}/{}",
                e["kind"].as_str().unwrap().to_lowercase(),
                e["metadata"]["namespace"].as_str().unwrap(),
                e["metadata"]["name"].as_str().unwrap()
            )
        })
        .collect()
}

#[tokio::test]
async fn the_catalog_lists_every_deployment_as_backstage_entities() {
    let p = Portal::start().await;
    let all = p.get("/entities").await;
    let all = all.as_array().unwrap();
    assert_eq!(all.len(), 25);
    for e in all {
        assert_eq!(e["apiVersion"], "backstage.io/v1alpha1", "{e}");
        let annotations = &e["metadata"]["annotations"];
        assert!(annotations["seikika.com/id"].is_string());
        assert_eq!(
            annotations["backstage.io/managed-by-location"],
            "seikika:acme-portal"
        );
        assert!(e["metadata"]["uid"].as_str().unwrap().len() == 36);
    }
    let payments = p.get("/entities/by-name/component/acme/payments").await;
    assert_eq!(payments["spec"]["owner"], "group:acme/payments");
    assert_eq!(payments["spec"]["lifecycle"], "production");
    let uid = payments["metadata"]["uid"].as_str().unwrap();
    assert_eq!(
        p.get(&format!("/entities/by-uid/{uid}")).await["metadata"]["name"],
        "payments"
    );
    let ancestry = p
        .get("/entities/by-name/component/acme/payments/ancestry")
        .await;
    assert_eq!(ancestry["rootEntityRef"], "component:acme/payments");
}

#[tokio::test]
async fn filters_and_relations_read_across_companies() {
    let p = Portal::start().await;
    let prod = p
        .get("/entities?filter=kind=component,spec.lifecycle=production")
        .await;
    assert!(!prod.as_array().unwrap().is_empty());
    assert!(
        prod.as_array()
            .unwrap()
            .iter()
            .all(|e| e["spec"]["lifecycle"] == "production")
    );
    let owned = p
        .get("/entities?filter=relations.ownedBy=group:acme/platform&fields=kind,metadata.name,metadata.namespace")
        .await;
    assert!(
        refs(&owned).contains(&"component:acme/design-system".to_owned()),
        "{owned}"
    );
    assert_eq!(
        owned[0].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["kind", "metadata"]
    );
    // Initech consumes Acme's identity API through the operator's alias table.
    let api = p.get("/entities/by-name/api/acme/identity").await;
    let consumers: Vec<&str> = api["relations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["type"] == "apiConsumedBy")
        .map(|r| r["targetRef"].as_str().unwrap())
        .collect();
    assert_eq!(consumers, ["component:initech/tps-reports"]);
    // One person in two deployments is one user, a member of both companies' teams.
    let jun = p
        .get("/entities?filter=kind=user,spec.profile.email=jun@acme.example")
        .await;
    assert_eq!(refs(&jun), ["user:default/jun-acme.example"]);
    let member_of = &jun[0]["spec"]["memberOf"];
    for team in ["group:acme/payments", "group:globex/payments"] {
        assert!(
            member_of.as_array().unwrap().contains(&json!(team)),
            "{member_of}"
        );
    }
    let team = p.get("/entities/by-name/group/acme/payments").await;
    assert!(
        team["spec"]["members"]
            .as_array()
            .unwrap()
            .contains(&json!("user:default/jun-acme.example"))
    );
}

/// As Backstage's own code has it. A script that reads one page misses entities when this gets lower.
#[tokio::test]
async fn a_page_of_a_query_has_200_entities_unless_asked() {
    let p = Portal::start().await;
    let fixture = std::fs::read_to_string(portal().join("fixtures/acme.ndjson")).unwrap();
    let mut records = fixture
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    let one = records
        .find(|r| r["kind"] == "backstage-component")
        .unwrap()
        .to_string();
    let name = serde_json::from_str::<Value>(&one).unwrap()["data"]["name"].clone();
    let many: Vec<Value> = (0..201)
        .map(|n| {
            let other = one.replace(name.as_str().unwrap(), &format!("copy-{n}"));
            serde_json::from_str(&other).unwrap()
        })
        .collect();
    let ingest = p.http.post(format!("{}/v1/ingest", p.url));
    let ingest = ingest.header("x-seikika-connector", "acme").json(&many);
    let answer = ingest.send().await.unwrap();
    assert_eq!(answer.status(), 202);
    let answer: Value = answer.json().await.unwrap();
    p.wait(answer["input_version"].as_u64().unwrap()).await;
    let query = "/entities/by-query?filter=kind=component";
    for (limit, items) in [("", 200), ("&limit=201", 201)] {
        let page = p.get(&format!("{query}{limit}")).await;
        assert_eq!(page["items"].as_array().unwrap().len(), items, "{limit}");
        assert!(page["totalItems"].as_u64() > Some(200), "{limit}");
        assert!(page["pageInfo"]["nextCursor"].is_string(), "{limit}");
    }
}

#[tokio::test]
async fn queries_page_in_order_and_refs_answer_in_order() {
    let p = Portal::start().await;
    let first = p
        .get("/entities/by-query?filter=kind=component&limit=2&orderField=metadata.name,asc")
        .await;
    let total = first["totalItems"].as_u64().unwrap() as usize;
    assert!(total > 2);
    let mut names: Vec<String> = Vec::new();
    let mut page = first;
    loop {
        names.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["metadata"]["name"].as_str().unwrap().to_owned()),
        );
        let Some(next) = page["pageInfo"]["nextCursor"].as_str() else {
            break;
        };
        page = p
            .get(&format!("/entities/by-query?cursor={next}&limit=2"))
            .await;
        assert!(page["pageInfo"]["prevCursor"].is_string());
    }
    assert_eq!(names.len(), total);
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);

    let found = p
        .get("/entities/by-query?fullTextFilterTerm=TPS&fullTextFilterFields=metadata.title,metadata.name")
        .await;
    assert!(
        refs(&found["items"]).contains(&"component:initech/tps-reports".to_owned()),
        "{found}"
    );
    let bad = p
        .http
        .get(p.catalog("/entities/by-query?cursor=not-a-cursor"))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 400);
    assert_eq!(
        bad.json::<Value>().await.unwrap()["error"]["name"],
        "InputError"
    );
    // Paging past the end, or by nothing, ends rather than overflowing or repeating a page.
    let past = p
        .get(&format!(
            "/entities/by-query?filter=kind=component&offset={}&limit=2",
            usize::MAX
        ))
        .await;
    assert_eq!(past["items"], json!([]), "{past}");
    assert!(past["pageInfo"]["nextCursor"].is_null(), "{past}");
    let none = p
        .get("/entities/by-query?filter=kind=component&limit=0")
        .await;
    assert!(none["pageInfo"]["nextCursor"].is_null(), "{none}");

    let by_refs: Value = p
        .http
        .post(p.catalog("/entities/by-refs"))
        .json(
            &json!({"entityRefs": ["api:acme/identity", "component:nowhere/missing"],
            "fields": ["kind"]}),
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(by_refs["items"], json!([{"kind": "API"}, null]));

    // A body that is not the shape asked for, or names too many refs, is Backstage's InputError.
    let too_many = json!({"entityRefs": vec!["api:acme/identity"; 10_001]});
    for (path, body) in [
        ("/entities/by-refs", "not json".to_owned()),
        ("/entities/by-refs", json!({"entityRefs": [1]}).to_string()),
        ("/entities/by-refs", too_many.to_string()),
        ("/refresh", json!({}).to_string()),
    ] {
        let r = p
            .http
            .post(p.catalog(path))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 400, "{path}");
        let answer: Value = r.json().await.unwrap();
        assert_eq!(answer["error"]["name"], "InputError", "{path}: {answer}");
    }
}

#[tokio::test]
async fn facets_count_and_writes_are_refused() {
    let p = Portal::start().await;
    let components = p.get("/entities?filter=kind=component").await;
    let facets = p
        .get("/entity-facets?facet=kind&facet=spec.lifecycle&filter=kind=component")
        .await;
    assert_eq!(
        facets["facets"]["kind"],
        json!([{"value": "Component", "count": components.as_array().unwrap().len()}])
    );
    assert!(
        !facets["facets"]["spec.lifecycle"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let location = p
        .http
        .post(p.catalog("/locations"))
        .json(&json!({"type": "url", "target": "https://example.com/catalog-info.yaml"}))
        .send()
        .await
        .unwrap();
    assert_eq!(location.status(), 501);
    let delete = p.http.delete(p.catalog("/entities/by-uid/some-uid"));
    assert_eq!(delete.send().await.unwrap().status(), 501);
    let missing = p
        .http
        .get(p.catalog("/entities/by-name/component/acme/nothing"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
    assert_eq!(
        missing.json::<Value>().await.unwrap()["error"]["name"],
        "NotFoundError"
    );
}

#[tokio::test]
async fn a_refresh_reaches_the_portal_and_a_new_snapshot_reaches_the_catalog() {
    let p = Portal::start().await;
    let refreshed = p
        .http
        .post(p.catalog("/refresh"))
        .json(&json!({"entityRef": "component:initech/tps-reports"}))
        .send()
        .await
        .unwrap();
    // The connectors here are remote and none is connected, so the portal says no one can
    // refresh it: the request reached the portal as the caller, and its answer came back.
    assert_eq!(refreshed.status(), 409);
    let answer: Value = refreshed.json().await.unwrap();
    assert_eq!(answer["error"]["name"], "ConflictError");
    assert!(
        answer["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no registered connector can refresh component:initech/tps-reports"),
        "{answer}"
    );

    // A record the connector reads later is in the next request's catalog, though the surface
    // keeps catalogs for ten minutes: a new snapshot starts a new one.
    let record = json!({"type": "record", "kind": "backstage-component",
    "externalId": "acme:component:default/new-service",
    "data": {"deployment": "acme", "kind": "Component", "ref": "component:default/new-service",
        "slug": "acme/new-service", "name": "new-service", "namespace": "default",
        "metadata": {"name": "new-service", "namespace": "default"},
        "spec": {"type": "service", "lifecycle": "experimental"}, "relations": [
            {"type": "dependsOn", "target": {"kind": "component", "slug": "acme/payments"}},
            {"type": "dependsOn", "target": {"kind": "resource", "slug": "acme/database"}},
            {"type": "dependsOn", "target": {"kind": "group", "slug": "acme/payments"}}
        ]}});
    let database = json!({"type":"record","kind":"backstage-resource","externalId":"acme:resource:default/database",
        "data":{"deployment":"acme","kind":"Resource","ref":"resource:default/database","slug":"acme/database",
        "name":"database","namespace":"default","metadata":{"name":"database"},"spec":{"type":"database"},"relations":[]}});
    let r = p
        .http
        .post(format!("{}/v1/ingest", p.url))
        .header("x-seikika-connector", "acme")
        .body(json!([record, database]).to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 202, "{}", r.text().await.unwrap());
    let v = r.json::<Value>().await.unwrap()["input_version"]
        .as_u64()
        .unwrap();
    p.wait(v).await;
    let fresh = p.get("/entities/by-name/component/acme/new-service").await;
    assert_eq!(fresh["spec"]["lifecycle"], "experimental");
    let dependencies: Vec<_> = fresh["relations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "dependsOn")
        .map(|e| &e["targetRef"])
        .collect();
    assert_eq!(
        dependencies,
        ["component:acme/payments", "resource:acme/database"]
    );
    let db = p.get("/entities/by-name/resource/acme/database").await;
    assert!(
        db["relations"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"dependencyOf","targetRef":"component:acme/new-service"}))
    );
}

/// `ada` is an administrator and `oli` is on call. Everyone may view every entity.
struct Permissions(Value);

#[async_trait::async_trait]
impl Authorizer for Permissions {
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        Ok(match relation {
            "admin" => user == "user:ada",
            "member" => user == "user:oli" && object == "group:oncall",
            _ => false,
        })
    }

    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        let mut answers = Vec::new();
        for (user, relation, object) in checks {
            answers.push(self.check(user, relation, object).await?);
        }
        Ok(answers)
    }

    async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn model(&self) -> &Value {
        &self.0
    }

    async fn sync_tuples(&self, _: &[Tuple], _: &[Tuple]) -> Result<(), String> {
        Ok(())
    }
}

/// Backstage's own clients see a restricted field when their user is in a group named for it: in
/// the entity, and in what filters, queries and counts say of it.
#[tokio::test]
async fn a_restricted_field_answers_only_who_may_read_it() {
    let restrict = |document: &mut Value| {
        let kinds = document["kinds"].as_array_mut().unwrap();
        let component = kinds.iter_mut().find(|k| k["name"] == "Component");
        let fields = &mut component.unwrap()["fields"];
        fields["lifecycle"]["facet"] = json!("operator");
        fields["type"]["facet"] = json!("operator");
        document["authz"] = json!({"model": "model.fga", "tuples": [], "readers":
            [{"groups": ["group:oncall"], "fields": {"Component": ["lifecycle"]}}]});
    };
    let model = "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define member: [user]\ntype portal\n  relations\n    define admin: [user]\n";
    let model = seikika_authz::fga_dsl::to_json(model).unwrap();
    let p = Portal::start_with(restrict, Some(Arc::new(Permissions(model)))).await;
    let filtered = "/entities?filter=kind=component,spec.lifecycle=production";
    let queried = "/entities/by-query?filter=kind=component,spec.lifecycle=production&limit=1";
    let counted = "/entity-facets?facet=spec.lifecycle&facet=spec.type&filter=kind=component";
    let admin = p.get_as("ada", filtered).await.as_array().unwrap().len();
    assert!(admin > 0);
    for (user, lifecycle, ty) in [
        ("ada", true, true),
        ("oli", true, false),
        ("ken", false, false),
    ] {
        let found = p.get_as(user, filtered).await;
        let expected = if lifecycle { admin } else { 0 };
        assert_eq!(found.as_array().unwrap().len(), expected, "{user}");
        let total = &p.get_as(user, queried).await["totalItems"];
        assert_eq!(total, &json!(expected), "{user}");
        let counts = p.get_as(user, counted).await["facets"].take();
        // A value that Backstage requires is `unknown` when it may not be told.
        let has = |facet: &str| {
            let mut values = counts[facet].as_array().unwrap().iter();
            values.any(|v| v["value"] != "unknown")
        };
        assert_eq!(
            (has("spec.lifecycle"), has("spec.type")),
            (lifecycle, ty),
            "{user}"
        );
        for entity in p
            .get_as(user, "/entities?filter=kind=component")
            .await
            .as_array()
            .unwrap()
        {
            let spec = &entity["spec"];
            assert_eq!(spec["type"] != "unknown", ty, "{user}: {spec}");
            assert_eq!(spec["lifecycle"] != "unknown", lifecycle, "{user}: {spec}");
        }
    }
}
