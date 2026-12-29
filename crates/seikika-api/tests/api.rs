//! REST API against the reference portal with the in-memory store: ingest, read-your-writes,
//! CEL filters (acceptance A5), projections, pagination and problem responses.

use seikika_store::SharedMem;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal")
}

async fn start() -> String {
    start_at(&portal()).await
}

async fn start_at(root: &Path) -> String {
    start_with_config(root, seikika_api::Config::default()).await
}

async fn start_with_config(root: &Path, config: seikika_api::Config) -> String {
    start_on(root, config, Arc::new(SharedMem::default())).await
}

async fn start_on(
    root: &Path,
    mut config: seikika_api::Config,
    store: Arc<dyn seikika_store::Store>,
) -> String {
    let src = seikika_model::load::load(root).unwrap();
    let (m, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    assert!(errors.is_empty());
    config.debounce = std::time::Duration::from_millis(20);
    let mode = seikika_authz::authn::Mode::parse(&config.auth_mode).unwrap();
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(mode),
        None,
    );
    let state =
        seikika_api::app_state_with(m.unwrap(), &src.document, store, None, config, authn, None);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    url
}

#[tokio::test]
async fn public_catalog_is_an_explicit_read_only_projection() {
    let client = reqwest::Client::new();
    let private = start().await;
    assert_eq!(
        client
            .get(format!("{private}/v1/views/home"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );

    let url = start_with_config(
        &portal(),
        seikika_api::Config {
            auth_mode: "cloudflare-access".into(),
            public_repositories: [
                ("repository:ledger".into(), "example/ledger".into()),
                ("repository:wiki".into(), "example/wiki".into()),
            ]
            .into(),
            ..Default::default()
        },
    )
    .await;
    let home = client
        .get(format!("{url}/v1/views/home"))
        .send()
        .await
        .unwrap();
    assert_eq!(home.headers()["cache-control"], "private, no-store");
    let home: Value = home.json().await.unwrap();
    assert_eq!(home["viewer"]["method"], "guest");
    assert_eq!(home["kinds"]["Repository"], 2);
    assert!(home.get("snapshot").is_none());

    let catalog = client
        .get(format!("{url}/v1/views/home?public_catalog=true"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert_eq!(catalog.headers()["cache-control"], "private, no-store");
    let catalog: Value = catalog.json().await.unwrap();
    assert_eq!(catalog["publicCatalog"], true);
    assert_eq!(
        catalog["catalog"]["Repository"],
        serde_json::json!(["repository:ledger", "repository:wiki"])
    );
    assert_eq!(
        catalog["entityOverview"]["repository:ledger"],
        serde_json::json!({
            "title": "example/ledger", "repositoryUrl": "https://github.com/example/ledger"
        })
    );
    assert_eq!(catalog["scores"], serde_json::json!({}));
    for field in ["snapshot", "entities", "actions", "viewer"] {
        assert!(catalog.get(field).is_none(), "{field} is private");
    }

    let list: Value = client
        .get(format!(
            "{url}/v1/entities?kind=repository&q=EXAMPLE&limit=1"
        ))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list["next_cursor"], "repository:ledger");
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    let detail: Value = client
        .get(format!("{url}/v1/views/entity/repository:ledger"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        detail["entity"],
        serde_json::json!({"id": "repository:ledger", "kind": "Repository",
        "fields": {"title": "example/ledger", "repositoryUrl": "https://github.com/example/ledger"}})
    );
    let hidden = client
        .get(format!("{url}/v1/views/entity/repository:checkout-web"))
        .send()
        .await
        .unwrap();
    assert_eq!(hidden.status(), 404);
    let invalid = client
        .get(format!(
            "{url}/v1/views/report?partial=true&public_catalog=true"
        ))
        .header("cf-access-jwt-assertion", "invalid")
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), 401);
    let invalid_catalog = client
        .get(format!("{url}/v1/views/home?public_catalog=true"))
        .header("cf-access-jwt-assertion", "invalid")
        .send()
        .await
        .unwrap();
    assert_eq!(invalid_catalog.status(), 204);

    let protected = [
        ("GET", "/v1/views/ops"),
        ("GET", "/v1/views/report"),
        ("GET", "/v1/views/report?partial=true"),
        ("GET", "/v1/snapshot"),
        ("GET", "/v1/actions"),
        ("POST", "/v1/actions/test/previews"),
        ("POST", "/v1/actions/test/runs"),
        ("GET", "/v1/runs"),
        ("POST", "/v1/runs/test/approvals"),
        ("POST", "/v1/entities/repository:ledger/refresh"),
        ("PUT", "/v1/entities/repository:ledger/native/title"),
        ("POST", "/mcp"),
    ];
    for (method, path) in protected {
        let response = client
            .request(method.parse().unwrap(), format!("{url}{path}"))
            .header("x-seikika-user", "dave")
            .json(&serde_json::json!({"id": 1, "value": "test"}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 401, "{method} {path}");
    }
}

#[tokio::test]
async fn ingest_then_read_with_filters() {
    let url = start().await;
    let mut h = reqwest::header::HeaderMap::new();
    h.insert("x-seikika-user", "dave".parse().unwrap());
    let c = reqwest::Client::builder()
        .default_headers(h)
        .build()
        .unwrap();
    let (batches, native) = seikika_store::read_fixtures(&portal()).unwrap();
    let mut last = 0;
    for (connector, batch) in &batches {
        let body = serde_json::to_string(batch).unwrap();
        let r = c
            .post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", connector)
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 202);
        last = r.json::<Value>().await.unwrap()["input_version"]
            .as_u64()
            .unwrap();
    }
    // Native write needs the entity: read-your-writes first.
    let r = c
        .get(format!(
            "{url}/v1/entities/repository:platform-infra?min_snapshot={last}"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers().contains_key("x-seikika-snapshot"));
    let n = &native[0];
    let r = c
        .put(format!("{url}/v1/entities/{}/native/{}", n.entity, n.field))
        .header("x-seikika-user", "dave")
        .json(&serde_json::json!({"value": n.value, "reason": n.reason}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 202);
    let v = r.json::<Value>().await.unwrap()["input_version"]
        .as_u64()
        .unwrap();

    // A5: repositories whose ownership isn't verified.
    let filter = "entity.ownership.status != 'verified'";
    let r: Value = c
        .get(format!("{url}/v1/entities"))
        .query(&[
            ("kind", "Repository"),
            ("filter", filter),
            ("fields", "ownership"),
            ("min_snapshot", &v.to_string()),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ids: Vec<&str> = r["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "repository:ledger",
            "repository:legacy-tool",
            "repository:platform-infra"
        ]
    );
    assert!(
        r["items"][0]["fields"].get("title").is_none(),
        "fields projection"
    );

    // A required equality narrows candidates through the field index; `|| false` stops the
    // narrowing, so both must page through the same entities.
    let pages = |filter: &'static str| {
        let (c, url) = (c.clone(), url.clone());
        async move {
            let (mut ids, mut cursor) = (Vec::new(), None::<String>);
            loop {
                let mut q = vec![("kind", "repository".to_owned()), ("filter", filter.into())];
                q.push(("limit", "1".into()));
                q.extend(cursor.take().map(|c| ("cursor", c)));
                let r: Value = c
                    .get(format!("{url}/v1/entities"))
                    .query(&q)
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap();
                ids.extend(
                    r["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| e["id"].clone()),
                );
                match r["next_cursor"].as_str() {
                    Some(c) => cursor = Some(c.to_owned()),
                    None => return ids,
                }
            }
        }
    };
    let narrowed = pages("entity.lifecycle == 'production'").await;
    assert!(narrowed.len() >= 2, "{narrowed:?}");
    assert_eq!(
        narrowed,
        pages("entity.lifecycle == 'production' || false").await
    );
    assert!(pages("entity.lifecycle == 'none'").await.is_empty());

    // Native value applied.
    let r: Value = c
        .get(format!(
            "{url}/v1/entities/repository:platform-infra?min_snapshot={v}"
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r["fields"]["tier"], "1");
    assert_eq!(r["provenance"]["tier"], "native");

    // Pagination.
    let page: Value = c
        .get(format!("{url}/v1/entities?kind=User&limit=2"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    let cursor = page["next_cursor"].as_str().unwrap().to_owned();
    let rest: Value = c
        .get(format!("{url}/v1/entities"))
        .query(&[("kind", "User"), ("cursor", cursor.as_str())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(rest["items"].as_array().unwrap().len(), 3);

    // Scorecards and problems.
    let r: Value = c
        .get(format!(
            "{url}/v1/entities/repository:checkout-web/scorecards"
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r["scorecards"]["ownership"]["level"], "bronze");
    let r = c
        .get(format!("{url}/v1/entities?filter=entity.("))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
    // A filter that would take minutes is refused, and so is a pattern that would take much memory.
    let ten = "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]";
    let nested = (0..7).fold("true".to_owned(), |inner, i| {
        format!("{ten}.all(a{i}, {inner})")
    });
    for (filter, status, code) in [
        (nested.as_str(), 422, "filter-too-expensive"),
        (
            "entity.title.matches('(a?){1000}(a?){1000}a{1000}')",
            400,
            "bad-filter",
        ),
    ] {
        let r = c
            .get(format!("{url}/v1/entities"))
            .query(&[("filter", filter)])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), status, "{filter}");
        let body: Value = r.json().await.unwrap();
        assert!(body.to_string().contains(code), "{body}");
    }
    let r = c
        .put(format!("{url}/v1/entities/repository:ledger/native/title"))
        .json(&serde_json::json!({"value": "x"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 409, "title is not a native field");
    let r = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "github")
        .body(r#"[{"type":"record","kind":"pull-request","externalId":"x:1","data":{}}]"#)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 422, "undeclared record kind");
    let r = c
        .post(format!("{url}/v1/ingest"))
        .body("[]")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    // One record can be as large as a frame of a connector in the image.
    for (size, status) in [(7 << 20, 202), (8 << 20, 413)] {
        let r = c
            .post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", "github")
            .json(
                &serde_json::json!([{"type": "log", "level": "info", "message": "x".repeat(size)}]),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), status, "{size}");
    }
}

const EDGES: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: edges, title: Edges, owner: group:maintainers, seikika: "0.1"}
connectors:
  - {name: things, package: builtin:git-files, runtime: remote, records: [thing, other]}
kinds:
  - name: Thing
    identityFrom: [connector:things]
    fields:
      id: {type: string}
      team: {type: string}
    sources: {default: [connector:things]}
    map:
      - {from: things/thing, id: "'thing:' + record.name", set: "{'id': 'alias-' + record.name, 'team': record.team}"}
  - name: THING
    identityFrom: [connector:things]
    fields:
      team: {type: string}
    sources: {default: [connector:things]}
    map:
      - {from: things/other, id: "'other:' + record.name", set: "{'team': record.team}"}
"#;

#[tokio::test]
async fn field_index_narrowing_respects_kind_case_and_the_entity_id() {
    let dir = std::env::temp_dir().join(format!("seikika-api-edges-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("seikika.yaml"), EDGES).unwrap();
    let url = start_at(&dir).await;
    let c = reqwest::Client::new();
    let record = |kind: &str, name: &str| {
        serde_json::json!({"type": "record", "kind": kind, "externalId": format!("{kind}:{name}"),
                           "data": {"name": name, "team": "a"}})
    };
    let batch = vec![
        record("thing", "x"),
        record("thing", "y"),
        record("other", "z"),
    ];
    let r: Value = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "things")
        .json(&batch)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let v = r["input_version"].as_u64().unwrap().to_string();
    let ids = |kind: &'static str, filter: &'static str| {
        let (c, url, v) = (c.clone(), url.clone(), v.clone());
        async move {
            let r: Value = c
                .get(format!("{url}/v1/entities"))
                .header("x-seikika-user", "dave")
                .query(&[("kind", kind), ("filter", filter), ("min_snapshot", &v)])
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let items = r["items"].as_array().unwrap_or_else(|| panic!("{r}"));
            items
                .iter()
                .map(|e| e["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(
        ids("thing", "entity.team == 'a'").await,
        ["other:z", "thing:x", "thing:y"],
        "`thing` names both kinds"
    );
    assert_eq!(
        ids("Thing", "entity.id == 'thing:x'").await,
        ["thing:x"],
        "a filter sees the entity id, not the field"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_dev_server_does_not_take_your_word_where_the_forge_says_who_you_are() {
    let dir = std::env::temp_dir().join(format!("seikika-api-identity-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = EDGES.to_owned()
        + "forges:\n  - {url: \"https://gitlab.example\", type: gitlab, identity: true}\n";
    std::fs::write(dir.join("seikika.yaml"), manifest).unwrap();
    let url = start_at(&dir).await;
    let c = reqwest::Client::new();
    for path in [
        "/v1/actions/any/runs",
        "/v1/runs/run_x/approvals",
        "/v1/runs/run_x/cancel",
    ] {
        let r = c
            .post(format!("{url}{path}"))
            .header("x-seikika-user", "dave")
            .json(&serde_json::json!({"entity": "thing:x", "inputs": {}}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 403, "{path}");
        let body: Value = r.json().await.unwrap();
        assert_eq!(body["code"], "identity-from-forge", "{path}: {body}");
    }
    let r = c
        .get(format!("{url}/v1/runs"))
        .header("x-seikika-user", "dave")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "reads stay open");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shared portal without a database starts empty each time, so no connector may take it for new.
#[tokio::test]
async fn a_shared_portal_that_forgets_its_records_is_not_called_new() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seikika.yaml"), EDGES).unwrap();
    let config = seikika_api::Config {
        auth_mode: "token".into(),
        connector_tokens: vec![("things".into(), "secret".into())],
        ..seikika_api::Config::default()
    };
    let url = start_with_config(dir.path(), config).await;
    let register = serde_json::json!([{"type": "register", "connector": "things", "version": "1",
                                       "instance": "i", "capabilities": {"resync": ["thing"]}}]);
    let r = reqwest::Client::new()
        .post(format!("{url}/v1/ingest"))
        .bearer_auth("secret")
        .json(&register)
        .send()
        .await
        .unwrap();
    let r: Value = r.json().await.unwrap();
    assert_eq!(r["welcome"]["type"], "welcome", "{r}");
    assert!(r["welcome"].get("new").is_none(), "{r}");
}

/// HTTP batch numbering through `/v1/ingest` (D01M939Q54YMW25S35NCQ97VXP5): a duplicate is answered
/// without being applied, a gap names the number expected, and a rejected batch uses up its number.
#[tokio::test]
async fn numbered_batches_apply_once_and_in_order_over_http() {
    let dir = std::env::temp_dir().join(format!("seikika-api-batches-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("seikika.yaml"), EDGES).unwrap();
    let url = start_at(&dir).await;
    let c = reqwest::Client::new();
    let post = |seq: &'static str, batch: Value| {
        c.post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", "things")
            .header("seikika-instance", "things-1")
            .header("seikika-batch", seq)
            .json(&batch)
            .send()
    };
    let thing = |team: &str| {
        serde_json::json!([{"type": "record", "kind": "thing", "externalId": "thing:x",
                            "data": {"name": "x", "team": team}}])
    };
    let register = serde_json::json!([{"type": "register", "connector": "things", "version": "0.1.0",
                                       "instance": "things-1", "capabilities": {"resync": ["thing"]}}]);

    let r = post("1", register.clone()).await.unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let first: Value = r.json().await.unwrap();
    assert_eq!(first["welcome"]["type"], "welcome", "{first}");
    assert_eq!(first["welcome"]["new"], true, "{first}");

    assert_eq!(first["input_version"], 0, "registration is control only");
    let r = post("2", thing("a")).await.unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let applied: Value = r.json().await.unwrap();
    assert_eq!(applied["input_version"], 1);
    let r: Value = post("2", thing("b")).await.unwrap().json().await.unwrap();
    assert_eq!(r["duplicate"], true, "{r}");
    let r: Value = post("1", register).await.unwrap().json().await.unwrap();
    assert_eq!(
        r["welcome"]["type"], "welcome",
        "a resent registration still gets its welcome: {r}"
    );
    assert!(
        r["welcome"].get("new").is_none(),
        "the portal has a record of it now: {r}"
    );

    let control: Value = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "things")
        .json(&serde_json::json!([{"type":"log","level":"info","message":"still running"}]))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(control["input_version"], applied["input_version"]);

    let r = post("4", thing("c")).await.unwrap();
    assert_eq!(r.status(), 409);
    assert_eq!(r.headers()["seikika-batch-expected"], "3");

    let undeclared = serde_json::json!([{"type": "record", "kind": "pull-request",
                                         "externalId": "x:1", "data": {}}]);
    assert_eq!(post("3", undeclared).await.unwrap().status(), 422);
    let r: Value = post("3", thing("d")).await.unwrap().json().await.unwrap();
    assert_eq!(
        r["duplicate"], true,
        "a rejected batch uses up its number: {r}"
    );

    let r = c
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "things")
        .header("seikika-batch", "0")
        .json(&thing("e"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400);

    let v = applied["input_version"].as_u64().unwrap().to_string();
    let e: Value = c
        .get(format!("{url}/v1/entities/thing:x"))
        .header("x-seikika-user", "dave")
        .query(&[("min_snapshot", &v)])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        e["fields"]["team"], "a",
        "neither the duplicate nor the refused batches applied: {e}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn remote_resync_completion_covers_reconciled_deletions() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seikika.yaml"), EDGES).unwrap();
    let url = start_at(dir.path()).await;
    let c = reqwest::Client::new();
    let post = |batch: Value| {
        c.post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", "things")
            .json(&batch)
            .send()
    };
    let record = |name: &str| {
        serde_json::json!({"type":"record","kind":"thing","externalId":format!("thing:{name}"),
            "data":{"name":name,"team":"a"}})
    };
    let seeded = post(serde_json::json!([
        {"type":"register","connector":"things","version":"1","instance":"fixture","capabilities":{"resync":["thing"]}},
        record("x"), record("y")
    ]))
    .await.unwrap().error_for_status().unwrap().json::<Value>().await.unwrap();
    let queue = c
        .get(format!("{url}/v1/connectors/things/commands?wait=1"))
        .header("x-seikika-connector", "things")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    let id = queue["commands"][0]["command_id"].as_str().unwrap();
    let mut kept = record("x");
    kept["command_id"] = serde_json::json!(id);
    let applied = post(serde_json::json!([
        {"type":"ack","command_id":id},
        kept,
        {"type":"snapshot_complete","command_id":id,"kind":"thing"},
        {"type":"complete","command_id":id,"status":"succeeded"},
        record("z")
    ]))
    .await
    .unwrap()
    .error_for_status()
    .unwrap()
    .json::<Value>()
    .await
    .unwrap();
    assert_eq!(
        applied["input_version"],
        seeded["input_version"].as_u64().unwrap() + 2
    );
    let command = c
        .get(format!("{url}/v1/commands/{id}?wait=5"))
        .header("x-seikika-user", "dave")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(command["status"], "succeeded", "{command}");
    assert_eq!(command["completed_version"], applied["input_version"]);
    assert!(command["snapshot"].is_string(), "{command}");
    for (id, expected) in [("thing:y", 404), ("thing:z", 200)] {
        let read = c
            .get(format!("{url}/v1/entities/{id}"))
            .header("x-seikika-user", "dave")
            .query(&[("min_snapshot", command["snapshot"].as_str().unwrap())])
            .send()
            .await
            .unwrap();
        assert_eq!(read.status(), expected, "entity {id}");
    }
}

/// A read that leaves out nearly everything removes nothing until an administrator accepts it.
#[tokio::test]
async fn an_administrator_accepts_a_large_removal_by_its_size() {
    let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: Some(seikika_telemetry::TelemetryMode::Local),
        ..Default::default()
    })
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seikika.yaml"), EDGES).unwrap();
    let url = start_at(dir.path()).await;
    let c = reqwest::Client::new();
    let post = async |batch: Value| {
        let sent = c.post(format!("{url}/v1/ingest"));
        let sent = sent.header("x-seikika-connector", "things").json(&batch);
        sent.send().await.unwrap().error_for_status().unwrap();
    };
    let as_admin = async |r: reqwest::RequestBuilder| {
        let answer = r.header("x-seikika-user", "dave").send().await.unwrap();
        (
            answer.status().as_u16(),
            answer.json::<Value>().await.unwrap(),
        )
    };
    let ask = |body: Value| {
        as_admin(
            c.post(format!("{url}/v1/connectors/things/resync"))
                .json(&body),
        )
    };
    // The source has only `thing:a` left. Returns the read as the portal tells it.
    let read = async || {
        let next = c.get(format!("{url}/v1/connectors/things/commands?wait=5"));
        let next = next.header("x-seikika-connector", "things").send().await;
        let next: Value = next.unwrap().json().await.unwrap();
        let id = next["commands"][0]["command_id"]
            .as_str()
            .unwrap()
            .to_owned();
        post(serde_json::json!([
            {"type":"ack","command_id":id},
            {"type":"record","command_id":id,"kind":"thing","externalId":"thing:a","data":{"name":"a","team":"t"}},
            {"type":"snapshot_complete","command_id":id,"kind":"thing"},
            {"type":"complete","command_id":id,"status":"succeeded"}
        ]))
        .await;
        as_admin(c.get(format!("{url}/v1/commands/{id}?wait=5")))
            .await
            .1
    };
    let kept = async || {
        let all = as_admin(c.get(format!("{url}/v1/connectors"))).await.1;
        all["connectors"][0]["held_removals"].clone()
    };
    let thing = serde_json::json!({"kind": "thing"});
    assert_eq!(ask(thing.clone()).await.0, 409, "before it registers");
    let mut batch = vec![
        serde_json::json!({"type":"register","connector":"things","version":"1",
        "instance":"fixture","capabilities":{"resync":["thing"]}}),
    ];
    batch.extend((0..20).map(|n| {
        serde_json::json!({"type":"record","kind":"thing","externalId":format!("thing:{n}"),
            "data":{"name":n.to_string(),"team":"t"}})
    }));
    post(Value::Array(batch)).await;

    let first = read().await;
    assert_eq!(first["status"], "succeeded", "{first}");
    assert_eq!(first["held_removals"]["thing"]["missing"], 20, "{first}");
    assert_eq!(kept().await["thing"]["existing"], 21);
    let metrics = c.get(format!("{url}/metrics")).send().await.unwrap();
    let metrics = metrics.text().await.unwrap();
    let held = "seikika_connector_held_removals{connector=\"things\",kind=\"thing\"} 20";
    assert!(metrics.contains(held), "{metrics}");

    let other = serde_json::json!({"kind": "other"});
    assert_eq!(ask(other).await.0, 409, "it does not read all of this kind");
    assert_eq!(ask(serde_json::json!({"kind": "none"})).await.0, 404);
    // Twenty are gone, and fewer were accepted.
    let too_few = serde_json::json!({"kind": "thing", "accept_removals": 19});
    assert_eq!(ask(too_few).await.0, 202);
    assert_eq!(read().await["held_removals"]["thing"]["missing"], 20);

    let all = serde_json::json!({"kind": "thing", "accept_removals": 20});
    assert_eq!(ask(all).await.0, 202);
    let done = read().await;
    assert!(done.get("held_removals").is_none(), "{done}");
    assert_eq!(kept().await, serde_json::json!({}));
    let left = c.get(format!("{url}/v1/entities?kind=Thing"));
    let left = left.query(&[("min_snapshot", done["snapshot"].as_str().unwrap())]);
    let left = as_admin(left).await.1;
    assert_eq!(left["items"].as_array().unwrap().len(), 1, "{left}");
}

/// What the framework refuses by itself reads like every other refusal.
#[tokio::test]
async fn every_refusal_of_the_api_is_a_problem_document() {
    let url = start().await;
    let c = reqwest::Client::new();
    let as_dave = |r: reqwest::RequestBuilder| r.header("x-seikika-user", "dave").send();
    for (request, status, code) in [
        (
            c.get(format!("{url}/v1/entities?limit=many")),
            400,
            "invalid-request",
        ),
        (c.get(format!("{url}/v1/nothing-here")), 404, "not-found"),
        (
            c.delete(format!("{url}/v1/entities")),
            405,
            "method-not-allowed",
        ),
    ] {
        let r = as_dave(request).await.unwrap();
        assert_eq!(r.status(), status);
        assert_eq!(
            r.headers()["content-type"],
            "application/problem+json",
            "{status}"
        );
        assert_eq!(r.headers().contains_key("allow"), status == 405);
        let body: Value = r.json().await.unwrap();
        assert_eq!(body["code"], code, "{body}");
        assert!(!body["detail"].as_str().unwrap().is_empty(), "{body}");
    }
    // A page of the portal and its assets are not the API.
    let r = as_dave(c.delete(format!("{url}/"))).await.unwrap();
    assert_ne!(
        r.headers().get("content-type").map(|v| v.as_bytes()),
        Some(&b"application/problem+json"[..])
    );
}

fn service(name: &str, peer: &str, targets: &[&str]) -> Value {
    serde_json::json!({
        "type": "record", "kind": "service", "externalId": format!("service:{name}"),
        "data": {"name": name, "peer": peer, "targets": targets}
    })
}

async fn graph_fixture(records: &[Value]) -> String {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("seikika.yaml"),
        r#"
apiVersion: seikika.com/v1alpha1
portal: {name: edge-test, title: Graph probe, owner: "group:platform", seikika: "0.1"}
connectors:
  - name: local
    package: local
    runtime: remote
    config: {jobs: []}
    records: [service]
kinds:
  - name: Service
    identityFrom: [connector:local]
    fields:
      title: {type: string}
      peer: {type: ref, to: Service}
    relations: {uses: {to: Service, many: true}}
    sources: {default: [connector:local]}
    map:
      - from: local/service
        id: "'service:' + record.name"
        set: "{'title': record.name, 'peer': 'service:' + record.peer}"
        relations: {uses: "record.targets.map(t, 'service:' + t)"}
"#,
    )
    .unwrap();
    let url = start_at(dir.path()).await;
    ingest_services(&url, records).await;
    url
}

async fn ingest_services(url: &str, records: &[Value]) {
    let client = reqwest::Client::new();
    let result: Value = client
        .post(format!("{url}/v1/ingest"))
        .header("x-seikika-connector", "local")
        .json(records)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let version = result["input_version"].as_u64().unwrap();

    client
        .get(format!(
            "{url}/v1/entities?kind=Service&min_snapshot={version}"
        ))
        .header("x-seikika-user", "dave")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
}

#[tokio::test]
async fn replacing_a_snapshot_replaces_both_reverse_lookups() {
    let url = graph_fixture(&[
        service("a", "missing", &["b"]),
        service("b", "a", &[]),
        service("c", "missing", &[]),
    ])
    .await;
    let client = reqwest::Client::new();
    for target in ["b", "c"] {
        if target == "c" {
            ingest_services(
                &url,
                &[
                    service("a", "missing", &["c"]),
                    service("b", "missing", &[]),
                    service("c", "a", &[]),
                ],
            )
            .await;
        }
        let graph: Value = client
            .get(format!(
                "{url}/v1/entities/service:a/graph?direction=both&depth=1"
            ))
            .header("x-seikika-user", "dave")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let other = format!("service:{target}");
        assert_eq!(
            graph["edges"],
            serde_json::json!([
                {"from":"service:a", "relation":"uses", "to":other},
                {"from":other, "relation":"peer", "to":"service:a"},
            ])
        );
    }
}

#[tokio::test]
async fn graph_expands_each_depth_in_both_directions() {
    let url = graph_fixture(&[
        service("a", "a", &["a", "b", "c"]),
        service("b", "d", &[]),
        service("c", "d", &[]),
        service("d", "missing", &["e"]),
        service("e", "a", &[]),
    ])
    .await;
    let root = format!("{url}/v1/entities/service:a");
    let client = reqwest::Client::new();
    // b and c converge at d. Incoming references exclude implicit self-links,
    // while declared self-links are visible in both directions.
    let edge = |from: &str, relation: &str, to: &str| serde_json::json!({"from": format!("service:{from}"), "relation": relation, "to": format!("service:{to}")});
    let self_ref = &edge("a", "peer", "a");
    let aa = &edge("a", "uses", "a");
    let ab = &edge("a", "uses", "b");
    let ac = &edge("a", "uses", "c");
    let bd = &edge("b", "peer", "d");
    let cd = &edge("c", "peer", "d");
    let de = &edge("d", "uses", "e");
    let ea = &edge("e", "peer", "a");
    for (query, nodes, edges) in [
        ("direction=out&depth=1", "abc", vec![self_ref, aa, ab, ac]),
        (
            "direction=out&depth=2",
            "abcd",
            vec![self_ref, aa, ab, ac, bd, cd],
        ),
        (
            "direction=out&depth=3",
            "abcde",
            vec![self_ref, aa, ab, ac, bd, cd, de],
        ),
        ("direction=in&depth=1", "ae", vec![aa, ea]),
        ("direction=in&depth=2", "ade", vec![aa, de, ea]),
        ("direction=in&depth=3", "abcde", vec![aa, bd, cd, de, ea]),
        (
            "direction=both&depth=2",
            "abcde",
            vec![self_ref, aa, ab, ac, bd, cd, de, ea],
        ),
        ("relation=uses&depth=3", "abc", vec![aa, ab, ac]),
        ("relation=peer&depth=3", "ae", vec![self_ref, ea]),
        ("relation=absent", "a", vec![]),
    ] {
        let graph: Value = client
            .get(format!("{root}/graph?{query}"))
            .header("x-seikika-user", "dave")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let expected: Vec<_> = nodes
            .chars()
            .map(|name| {
                serde_json::json!({
                    "id": format!("service:{name}"), "kind": "Service", "title": name.to_string()
                })
            })
            .collect();
        assert_eq!(graph["root"], "service:a", "{query}");
        assert_eq!(graph["nodes"], serde_json::json!(expected), "{query}");
        assert_eq!(graph["edges"], serde_json::json!(edges), "{query}");
    }
}

#[tokio::test]
async fn relation_views_keep_their_inbound_scope_and_limits() {
    let names: Vec<_> = (0..51).map(|i| format!("leaf{i:02}")).collect();
    let mut records: Vec<_> = names
        .iter()
        .map(|name| service(name, "other", &["hub"]))
        .collect();
    records.push(service(
        "hub",
        "other",
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
    ));
    records.push(service("other", "missing", &[]));
    let url = graph_fixture(&records).await;
    let client = reqwest::Client::new();
    let read = async |path: &str| {
        client
            .get(format!("{url}/v1/{path}"))
            .header("x-seikika-user", "dave")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let hub = read("entities/service:hub/view").await;
    let page = read("views/entity/service:hub").await;
    for direction in ["in", "out"] {
        let full = hub["relations"][direction].as_array().unwrap();
        assert_eq!(full.len(), if direction == "in" { 51 } else { 52 });
        assert_eq!(
            page["relations"][direction].as_array().unwrap(),
            &full[..50]
        );
    }
    let other = read("entities/service:other").await;
    assert_eq!(other["inbound"]["uses"], serde_json::json!([]));
    let view = read("entities/service:other/view").await;
    assert_eq!(view["relations"]["in"], serde_json::json!([]));
    let page = read("views/entity/service:other").await;
    let refs = page["relations"]["in"].as_array().unwrap();
    assert_eq!(refs.len(), 50);
    assert!(refs.iter().all(|e| e["relation"] == "peer"));
}

#[tokio::test]
async fn a_remote_connector_keeps_a_memory_that_only_it_can_read() {
    let url = start().await;
    let c = reqwest::Client::new();
    let push = |connector: &'static str, batch: Value| {
        c.post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", connector)
            .json(&batch)
            .send()
    };
    let register = |connector: &str| serde_json::json!([{"type": "register", "connector": connector, "version": "0.1.0", "instance": "i-1", "capabilities": {}}]);
    for (connector, listed) in [("idp", true), ("github", false)] {
        let r = push(connector, register(connector)).await.unwrap();
        let r: Value = r.json().await.unwrap();
        let features = r["welcome"]["features"]
            .as_array()
            .unwrap_or_else(|| panic!("{r}"));
        assert_eq!(features.iter().any(|f| f == "memory"), listed, "{r}");
    }

    let memory = |n: u64, version: u64| {
        serde_json::json!([
            {"type": "record", "kind": "connector-memory", "externalId": "idp:x",
             "data": {"n": n}, "if_version": version},
        ])
    };
    let r = push("idp", memory(1, 0)).await.unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let version = r.json::<Value>().await.unwrap()["input_version"].clone();
    let r = push("idp", memory(2, 0)).await.unwrap();
    assert_eq!(r.status(), 409);
    let r: Value = r.json().await.unwrap();
    assert!(r.to_string().contains("record-changed"), "{r}");

    let read = |header: &'static str, value: &'static str| {
        c.get(format!(
            "{url}/v1/connectors/idp/records?kind=connector-memory"
        ))
        .header(header, value)
        .send()
    };
    let r = read("x-seikika-connector", "idp").await.unwrap();
    let r: Value = r.json().await.unwrap();
    let expected =
        serde_json::json!([{"externalId": "idp:x", "version": version, "data": {"n": 1}}]);
    assert_eq!(r["records"], expected, "{r}");
    assert!(r["epoch"].is_string() && r["version"].as_u64() >= version.as_u64());
    for (header, value) in [
        ("x-seikika-connector", "github"),
        ("x-seikika-user", "dave"),
    ] {
        assert_eq!(read(header, value).await.unwrap().status(), 401, "{value}");
    }
}

/// A store that only does what every store must.
struct Plain(SharedMem);

#[async_trait::async_trait]
impl seikika_store::Store for Plain {
    async fn ingest(
        &self,
        connector: &str,
        batch: &[Value],
    ) -> Result<u64, seikika_store::StoreError> {
        self.0.ingest(connector, batch).await
    }
    async fn put_native(
        &self,
        values: Vec<seikika_store::NativeValue>,
    ) -> Result<u64, seikika_store::StoreError> {
        self.0.put_native(values).await
    }
    async fn input_version(&self) -> Result<u64, seikika_store::StoreError> {
        self.0.input_version().await
    }
    async fn snapshot(&self) -> Result<seikika_store::InputSnapshot, seikika_store::StoreError> {
        self.0.snapshot().await
    }
}

/// A connector that is offered a memory keeps nothing itself, so it would lose all it knows.
#[tokio::test]
async fn a_store_that_keeps_no_memory_offers_and_takes_none() {
    let plain = Arc::new(Plain(SharedMem::default()));
    let url = start_on(&portal(), seikika_api::Config::default(), plain).await;
    let push = async |batch: Value| {
        let c = reqwest::Client::new();
        let sent = c
            .post(format!("{url}/v1/ingest"))
            .header("x-seikika-connector", "idp")
            .json(&batch);
        let answer = sent.send().await.unwrap();
        (answer.status().as_u16(), answer.json().await.unwrap())
    };
    let (_, answer): (u16, Value) =
        push(serde_json::json!([{"type": "register", "connector": "idp",
        "version": "0.1.0", "instance": "i-1", "capabilities": {}}]))
        .await;
    let features = answer["welcome"]["features"].as_array().unwrap();
    assert!(!features.iter().any(|f| f == "memory"), "{answer}");
    let (status, answer) = push(
        serde_json::json!([{"type": "record", "kind": "connector-memory",
        "externalId": "idp:x", "data": {}, "if_version": 0}]),
    )
    .await;
    assert!(
        answer.to_string().contains("no-memory"),
        "{status} {answer}"
    );
}

#[tokio::test]
async fn a_plan_says_what_a_changed_manifest_does_to_the_stored_records() {
    let url = start().await;
    let client = reqwest::Client::new();
    let ask = async |user: &str, body: Value| {
        let sent = client.post(format!("{url}/v1/plans")).json(&body);
        let answer = sent.header("x-seikika-user", user).send().await.unwrap();
        (
            answer.status().as_u16(),
            answer.json::<Value>().await.unwrap(),
        )
    };
    let mut manifest = seikika_model::load::load(&portal()).unwrap().document;
    // No fixture and no snapshot has this one: it is only in the portal's store.
    let record = serde_json::json!([{"type": "record", "kind": "user", "externalId": "idp:new",
        "data": {"login": "newcomer", "name": "New Comer", "email": "new@acme.example"}}]);
    let sent = client.post(format!("{url}/v1/ingest")).json(&record);
    let sent = sent.header("x-seikika-connector", "idp").send().await;
    assert!(sent.unwrap().status().is_success());

    let (status, same) = ask("dave", serde_json::json!({"manifest": manifest})).await;
    assert_eq!(status, 200, "{same}");
    assert_eq!(same["plan"]["entities_removed"], serde_json::json!([]));
    assert_eq!(same["plan"]["fields"], serde_json::json!([]));

    let users = manifest["kinds"].as_array_mut().unwrap().iter_mut();
    let users = users
        .into_iter()
        .find(|kind| kind["name"] == "User")
        .unwrap();
    users["map"][0]["id"] = "'user:next-' + record.login".into();
    let changed = serde_json::json!({"manifest": manifest});
    let (status, plan) = ask("dave", changed).await;
    assert_eq!(status, 200, "{plan}");
    let removed = plan["plan"]["entities_removed"].to_string();
    assert!(removed.contains("user:newcomer"), "{removed}");

    manifest["kinds"] = "none".into();
    let (status, refused) = ask("dave", serde_json::json!({"manifest": manifest})).await;
    assert_eq!(
        (status, &refused["code"]),
        (422, &"invalid-manifest".into())
    );
}
