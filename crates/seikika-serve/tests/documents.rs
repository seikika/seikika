//! Documentation pages, API definitions and search over them, served from
//! `examples/backstage-docs` with an in-memory OpenFGA: a reader learns nothing of a document
//! they may not open from pages, navigation, links or search.
//! Needs the `openfga` binary (SEIKIKA_OPENFGA_BIN or PATH); skips otherwise.

use seikika_store::SharedMem;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn portal() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/backstage-docs")
}

/// A page of the payments component. Those under `internal/` need the details facet.
fn page(path: &str, content: &str) -> Value {
    json!({"type": "record", "kind": "document",
        "externalId": format!("git:acme/payments/catalog-info.yaml#component:payments!{path}"),
        "data": {"repo": "payments", "entityKind": "component", "name": "payments",
            "path": path, "format": "markdown", "content": content}})
}

async fn start(extra: &[Value]) -> Option<(String, Arc<seikika_api::AppState>)> {
    if std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_err()
    {
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set"
        );
        eprintln!("skipping: openfga binary not found");
        return None;
    }
    let mut src = seikika_model::load::load(&portal()).unwrap();
    // The fixtures are the connector's own records, so nothing needs to run beside the server.
    let connectors = src.document["connectors"].as_array_mut().unwrap();
    for connector in connectors {
        connector["runtime"] = "remote".into();
        connector.as_object_mut().unwrap().remove("config");
    }
    let component = src.document["kinds"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|k| k["name"] == "Component")
        .unwrap();
    let rules = component["documents"].as_array_mut().unwrap();
    let mut internal = rules[0].clone();
    let split = |test: &str, rule: &Value| {
        let document = rule["document"].as_str().unwrap();
        json!(format!(
            "record.path.startsWith('internal/') {test} ? null : ({document})"
        ))
    };
    rules[0]["document"] = split("", &rules[0]);
    internal["document"] = split("== false", &internal);
    internal["facet"] = "details".into();
    rules.push(internal);
    let (m, diagnostics) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let m = m.unwrap_or_else(|| panic!("{diagnostics:?}"));
    let dsl = std::fs::read_to_string(portal().join("authz/model.fga")).unwrap();
    let fga = seikika_authz::OpenFga::start(
        seikika_authz::Datastore::Memory,
        "seikika-documents",
        seikika_authz::fga_dsl::to_json(&dsl).unwrap(),
    )
    .await
    .unwrap();
    let store = Arc::new(SharedMem(Mutex::new(
        seikika_store::load_fixtures(&portal()).unwrap(),
    )));
    let config = seikika_api::Config {
        capabilities: seikika_serve::server::capabilities(),
        debounce: Duration::from_millis(20),
        ..Default::default()
    };
    let authn = seikika_authz::authn::Authenticator::new(
        seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
        None,
    );
    let state = seikika_api::app_state_with(
        m,
        &src.document,
        store,
        None,
        config,
        authn,
        Some(Arc::new(fga)),
    );
    let version = state.store.ingest("git-files", extra).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state.clone(), listener));
    let published = state.wait_for(version, Duration::from_secs(10)).await;
    assert!(published.is_some(), "the records were not published");
    Some((url, state))
}

async fn get(url: &str, user: &str, path: &str) -> (u16, Value) {
    let started = std::time::Instant::now();
    loop {
        let response = reqwest::Client::new()
            .get(format!("{url}{path}"))
            .header("x-seikika-user", user)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        if status == 200 {
            assert_eq!(response.headers()["cache-control"], "private, no-store");
        }
        // The first check of a snapshot may arrive before its tuples do; a client retries.
        if status != 503 || started.elapsed() > Duration::from_secs(10) {
            return (status, response.json().await.unwrap_or(Value::Null));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn listed<'a>(body: &'a Value, field: &str) -> Vec<&'a str> {
    let items = body["items"].as_array().unwrap();
    items.iter().filter_map(|i| i[field].as_str()).collect()
}

const PAYMENTS: &str = "/v1/entities/component:payments/docs";
const LEDGER: &str = "/v1/entities/component:ledger/docs";

#[tokio::test]
async fn pages_and_definitions_are_served_in_navigation_order() {
    let Some((url, _)) = start(&[]).await else {
        return;
    };
    let (_, index) = get(&url, "alice", PAYMENTS).await;
    assert_eq!(
        listed(&index, "path"),
        ["index.md", "guides/refunds.md", "guides/keys.md"]
    );
    assert_eq!(index["items"][1]["section"], json!(["Guides"]));
    let (status, page) = get(&url, "alice", &format!("{PAYMENTS}/index.md")).await;
    assert_eq!((status, &page["title"]), (200, &json!("Home")));
    let body = page["body"].to_string();
    assert!(body.contains("data:image/svg+xml;base64,"), "{body}");
    assert!(body.contains(r#""focus":"partial-refunds""#) && body.contains("guides/refunds.md"));
    // An image is part of the pages that show it, not a page.
    assert_eq!(
        get(&url, "alice", &format!("{PAYMENTS}/img/flow.svg"))
            .await
            .0,
        404
    );

    let api = "/v1/entities/api:payments/docs/api-definition";
    let (_, overview) = get(&url, "alice", api).await;
    assert_eq!(overview["api"]["operations"].as_array().unwrap().len(), 3);
    assert!(overview.get("source_text").is_none());
    let (_, whole) = get(&url, "alice", &format!("{api}?source_text=true")).await;
    assert!(whole["source_text"].as_str().unwrap().contains("openapi"));
    let one = format!("{api}?operation=POST%20/payments/%7Bid%7D/refunds");
    let (_, operation) = get(&url, "alice", &one).await;
    assert_eq!(operation["operation"]["operationId"], "createRefund");
    assert_eq!(
        get(&url, "alice", &format!("{api}?operation=GET%20/x"))
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn a_hidden_entity_leaves_no_trace_in_pages_lists_or_search() {
    let Some((url, _)) = start(&[]).await else {
        return;
    };
    // The answer for a hidden entity is the answer for one that does not exist.
    for path in ["", "/index.md", "/missing.md"] {
        let (status, hidden) = get(&url, "alice", &format!("{LEDGER}{path}")).await;
        let absent = format!("/v1/entities/component:absent/docs{path}");
        let (also, absent) = get(&url, "alice", &absent).await;
        assert_eq!((status, also), (404, 404));
        assert_eq!(
            hidden["detail"]
                .as_str()
                .unwrap()
                .replace("ledger", "absent"),
            absent["detail"].as_str().unwrap()
        );
    }
    let (_, all) = get(&url, "alice", "/v1/docs").await;
    assert_eq!(
        listed(&all, "entity"),
        ["api:payments", "component:payments"]
    );
    let (_, all) = get(&url, "bob", "/v1/docs").await;
    assert!(listed(&all, "entity").contains(&"component:ledger"));

    // Words of the page, the inline definition's operation and the entity itself.
    for query in ["heliotrope", "reversals", "reverseEntry", "books"] {
        let (_, none) = get(&url, "alice", &format!("/v1/search?q={query}")).await;
        assert_eq!(
            (&none["total"], &none["items"]),
            (&json!(0), &json!([])),
            "{query}"
        );
        let (_, some) = get(&url, "bob", &format!("/v1/search?q={query}")).await;
        assert!(
            listed(&some, "entity")
                .iter()
                .any(|e| e.ends_with(":ledger")),
            "{query}"
        );
    }
    let (_, none) = get(&url, "alice", "/v1/search?q=ledger&entity=component:ledger").await;
    assert_eq!(none["total"], 0);
    assert_eq!(
        get(&url, "alice", "/v1/search?q=x&type=secret").await.0,
        400
    );
}

#[tokio::test]
async fn a_document_facet_hides_pages_links_and_search_results() {
    let pages = [
        page(
            "public.md",
            "# Public\n\nSee [the runbook](internal/runbook.md).\n",
        ),
        page(
            "internal/runbook.md",
            "# Runbook\n\nThe word is marigold.\n",
        ),
    ];
    let Some((url, _)) = start(&pages).await else {
        return;
    };
    let runbook = format!("{PAYMENTS}/internal/runbook.md");
    // Alice's group owns payments. Bob may see payments, but not its details.
    assert_eq!(get(&url, "alice", &runbook).await.0, 200);
    assert_eq!(get(&url, "bob", &runbook).await.0, 404);
    let (_, index) = get(&url, "bob", PAYMENTS).await;
    assert!(!listed(&index, "path").contains(&"internal/runbook.md"));
    let (_, all) = get(&url, "bob", "/v1/docs").await;
    let count = |all: &Value| {
        let items = all["items"].as_array().unwrap();
        let payments = items.iter().find(|i| i["entity"] == "component:payments");
        payments.unwrap()["documents"].as_u64().unwrap()
    };
    let (_, own) = get(&url, "alice", "/v1/docs").await;
    assert_eq!(count(&own), count(&all) + 1);
    // The link keeps its words and loses its address, so it does not say the page exists.
    let public = format!("{PAYMENTS}/public.md");
    let (_, shown) = get(&url, "bob", &public).await;
    let shown = shown["body"].to_string();
    assert!(
        shown.contains("the runbook") && !shown.contains("internal"),
        "{shown}"
    );
    let (_, shown) = get(&url, "alice", &public).await;
    assert!(shown["body"].to_string().contains("internal/runbook.md"));
    let (_, found) = get(&url, "bob", "/v1/search?q=marigold").await;
    assert_eq!(found["total"], 0);
    let (_, found) = get(&url, "alice", "/v1/search?q=marigold").await;
    assert_eq!(listed(&found, "path"), ["internal/runbook.md"]);
}

#[tokio::test]
async fn hidden_matches_do_not_change_what_others_see_in_search() {
    let Some((url, _)) = start(&[]).await else {
        return;
    };
    let Some((more, _)) = start(&[
        page("internal/a.md", "# Refund secrets\n\nrefund refund key\n"),
        page("internal/b.md", "# More refund secrets\n\nrefund refund\n"),
    ])
    .await
    else {
        return;
    };
    let search = "/v1/search?q=refund%20key";
    let (_, mut before) = get(&url, "bob", search).await;
    let (_, mut after) = get(&more, "bob", search).await;
    for body in [&mut before, &mut after] {
        body.as_object_mut().unwrap().remove("snapshot");
    }
    assert!(before["total"].as_u64().unwrap() > 1);
    assert_eq!(before, after);
}

#[tokio::test]
async fn changed_and_deleted_documents_follow_the_connector() {
    let Some((url, state)) = start(&[page("new.md", "# New\n\nperiwinkle\n")]).await else {
        return;
    };
    let (_, found) = get(&url, "bob", "/v1/search?q=periwinkle").await;
    assert_eq!(found["total"], 1);
    let publish = async |message: Value| {
        let version = state.store.ingest("git-files", &[message]).await.unwrap();
        state.changed.notify_one();
        let published = state.wait_for(version, Duration::from_secs(10)).await;
        assert!(published.is_some());
    };
    publish(page("new.md", "# Newer\n\ncornflower\n")).await;
    let (_, found) = get(&url, "bob", "/v1/search?q=periwinkle").await;
    assert_eq!(found["total"], 0);
    let (_, found) = get(&url, "bob", "/v1/search?q=cornflower").await;
    assert_eq!(found["items"][0]["pageTitle"], "Newer");
    let id = page("new.md", "")["externalId"].clone();
    publish(json!({"type": "delete", "kind": "document", "externalId": id})).await;
    let (_, found) = get(&url, "bob", "/v1/search?q=cornflower").await;
    assert_eq!(found["total"], 0);
    assert_eq!(get(&url, "bob", &format!("{PAYMENTS}/new.md")).await.0, 404);
}

#[tokio::test]
async fn a_record_that_is_no_document_is_reported_and_the_rest_are_served() {
    let mut escaping = page("x.md", "# X\n");
    escaping["data"]["path"] = "../x.md".into();
    let mut stray = page("y.md", "# Y\n");
    stray["externalId"] = "git:acme/gone/catalog-info.yaml#component:gone!y.md".into();
    stray["data"]["name"] = "gone".into();
    let mut twice = page("index.md", "# Another\n");
    twice["externalId"] = "git:acme/other/catalog-info.yaml#component:payments!index.md".into();
    let Some((url, state)) = start(&[escaping, stray, twice]).await else {
        return;
    };
    let snapshot = state.snapshot().unwrap();
    let codes: Vec<&str> = snapshot
        .derived
        .diagnostics
        .iter()
        .map(|d| d.code)
        .filter(|c| c.starts_with("documents."))
        .collect();
    for code in [
        "documents.error",
        "documents.no-entity",
        "documents.duplicate",
    ] {
        assert!(codes.contains(&code), "{code}: {codes:?}");
    }
    let (_, index) = get(&url, "alice", PAYMENTS).await;
    assert_eq!(index["items"].as_array().unwrap().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn large_answers_that_wait_for_their_client_are_limited() {
    let mut image = page("large.png", &"A".repeat(7 << 20));
    image["data"]["format"] = "image".into();
    let large = page("large.md", "# Large\n\n![Drawing](large.png)\n");
    let Some((url, _state)) = start(&[image, large]).await else {
        return;
    };
    let path = format!("{PAYMENTS}/large.md");
    let (status, shown) = get(&url, "alice", &path).await;
    assert_eq!((status, &shown["title"]), (200, &json!("Large")));
    // Clients that read the head of an answer and not its body.
    let ask = || async {
        let request = reqwest::Client::new().get(format!("{url}{path}"));
        let answer = request.header("x-seikika-user", "alice").send().await;
        answer.unwrap()
    };
    let mut held = Vec::new();
    let refused = loop {
        let answer = ask().await;
        if answer.status() != 200 {
            break answer;
        }
        assert_eq!(answer.headers()["content-type"], "application/json");
        assert!(answer.headers().contains_key("x-seikika-snapshot"));
        held.push(answer);
        assert!(held.len() < 20, "nothing limits the answers that wait");
    };
    assert_eq!(refused.status(), 429);
    assert!(refused.headers().contains_key("retry-after"));
    // Short pages, and large ones for others, are still served.
    assert_eq!(
        get(&url, "alice", &format!("{PAYMENTS}/index.md")).await.0,
        200
    );
    assert_eq!(get(&url, "grace", &path).await.0, 200);
    drop(held);
    let started = std::time::Instant::now();
    while ask().await.status() != 200 {
        assert!(started.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
