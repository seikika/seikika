//! `GET /v1/entities/{id}/workloads` and the MCP `workloads` tool over an in-memory store
//! (docs/design/kubernetes-workloads.md). Who may see workloads is in `authz.rs`.

use seikika_store::{SharedMem, Store};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A portal of one kind whose entities carry their selection as a field.
fn portal() -> Value {
    let cluster = |name: &str| {
        json!({"name": name, "package": "seikika-connector-kubernetes-not-installed",
               "runtime": "remote", "config": {"cluster": name},
               "records": ["kubernetes-workload"]})
    };
    json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "acme", "owner": "group:platform", "seikika": "0.5"},
        "connectors": [
            {"name": "inv", "package": "seikika-connector-git-files-not-installed",
             "runtime": "remote", "records": ["service"]},
            cluster("east"), cluster("west"),
        ],
        "kinds": [{
            "name": "Service", "owner": "group:platform", "identityFrom": ["connector:inv"],
            "fields": {"name": {"type": "string"}, "kubernetes": {"type": "object"}},
            "sources": {"default": ["connector:inv"]},
            "map": [{"from": "inv/service", "id": "'service:' + record.name",
                     "set": "{'name': record.name, 'kubernetes': record.kubernetes}"}],
            "workloads": {"from": "*/kubernetes-workload",
                          "select": "has(entity.kubernetes) ? entity.kubernetes : null"},
        }],
    })
}

fn workload(cluster: &str, namespace: &str, name: &str, status: &str) -> Value {
    json!({"type": "record", "kind": "kubernetes-workload",
    "externalId": format!("kubernetes:{cluster}/{namespace}/deployment/{name}"),
    "data": {"cluster": cluster, "namespace": namespace, "kind": "Deployment", "name": name,
        "status": status, "replicas": {"desired": 2, "ready": 1},
        "labels": {"app": name}, "podLabels": {"app": name, "part-of": "shop"},
        "problems": if status == "degraded" {
            json!([{"object": "Pod/x", "reason": "CrashLoopBackOff", "message": "It crashes."}])
        } else {
            json!([])
        }}})
}

/// Serve the portal with one service per selection, named `s0`, `s1` and so on.
async fn start(selections: &[Value]) -> String {
    start_as(portal(), selections).await
}

async fn start_as(document: Value, selections: &[Value]) -> String {
    let (m, errors) = seikika_model::validate_manifest(&document, "seikika.yaml");
    assert!(errors.is_empty(), "{errors:?}");
    let store = Arc::new(SharedMem(Mutex::new(seikika_store::MemStore::new())));
    let services: Vec<Value> = selections
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({"type": "record", "kind": "service", "externalId": format!("s{i}"),
                   "data": {"name": format!("s{i}"), "kubernetes": s}})
        })
        .collect();
    store.ingest("inv", &services).await.unwrap();
    let east = [
        workload("east", "shop", "api", "healthy"),
        workload("east", "shop", "worker", "degraded"),
        workload("east", "staging", "api", "healthy"),
    ];
    store.ingest("east", &east).await.unwrap();
    let west = [workload("west", "shop", "api", "progressing")];
    store.ingest("west", &west).await.unwrap();
    let state = seikika_api::app_state(
        m.unwrap(),
        &document,
        store,
        None,
        seikika_api::Config {
            capabilities: seikika_serve::server::capabilities(),
            ..Default::default()
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(seikika_api::serve(state, listener));
    for _ in 0..100 {
        let ready = reqwest::get(format!("{url}/readyz")).await;
        if ready.is_ok_and(|r| r.status().is_success()) {
            return url;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server not ready");
}

fn path(url: &str, id: &str) -> String {
    format!("{url}/v1/entities/service:{id}/workloads")
}

async fn send(request: reqwest::RequestBuilder) -> reqwest::Response {
    request
        .header("x-seikika-user", "alice")
        .send()
        .await
        .unwrap()
}

async fn read(url: &str, id: &str) -> Value {
    let r = send(reqwest::Client::new().get(path(url, id))).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["cache-control"], "private, no-store");
    r.json().await.unwrap()
}

fn found(v: &Value) -> Vec<String> {
    let items = v["items"].as_array().unwrap();
    let ids = items.iter().map(|w| w["id"].as_str().unwrap());
    ids.map(|id| {
        id.trim_start_matches("kubernetes:")
            .replace("/deployment", "")
    })
    .collect()
}

#[tokio::test]
async fn a_selection_finds_workloads_by_label_namespace_and_cluster() {
    let cases = [
        // Those that need attention come first, then by cluster, namespace and name.
        (
            json!({"selector": "part-of=shop"}),
            vec![
                "east/shop/worker",
                "west/shop/api",
                "east/shop/api",
                "east/staging/api",
            ],
        ),
        (
            json!({"selector": "app=api", "namespace": "shop"}),
            vec!["west/shop/api", "east/shop/api"],
        ),
        (
            json!({"selector": "app=api", "cluster": "east"}),
            vec!["east/shop/api", "east/staging/api"],
        ),
        (
            json!({"selector": "part-of=shop,app notin (api)"}),
            vec!["east/shop/worker"],
        ),
        (json!({"selector": "app=nothing"}), vec![]),
    ];
    let selections: Vec<Value> = cases.iter().map(|(s, _)| s.clone()).collect();
    let url = start(&selections).await;
    for (i, (selection, want)) in cases.iter().enumerate() {
        let v = read(&url, &format!("s{i}")).await;
        assert_eq!(&found(&v), want, "{selection}");
        assert_eq!(v["total"], want.len());
        assert_eq!(v["selection"]["selector"], selection["selector"]);
        let clusters = v["clusters"].as_array().unwrap().len();
        let one = selection.get("cluster").is_some();
        assert_eq!(clusters, if one { 1 } else { 2 }, "{v}");
        // Never read by a connector here, which is not the same as read and empty.
        assert!(v["clusters"][0]["last_read"].is_null());
    }
}

#[tokio::test]
async fn what_cannot_be_selected_says_why_and_shows_nothing() {
    let url = start(&[
        Value::Null,
        json!({"selector": ""}),
        json!({"selector": "app in (api"}),
        json!({"selector": "app=api", "cluster": "north"}),
        json!({"label": "app=api"}),
    ])
    .await;
    let nowhere = read(&url, "s0").await;
    assert!(nowhere["selection"].is_null() && nowhere.get("problem").is_none());
    for (id, says) in [
        ("s1", "empty"),
        ("s2", "unbalanced parentheses"),
        ("s3", "no cluster named"),
        ("s4", "no valid selection"),
    ] {
        let v = read(&url, id).await;
        assert_eq!(found(&v), Vec::<String>::new());
        let problem = v["problem"].as_str().unwrap_or_default();
        assert!(problem.contains(says), "{id}: {v}");
    }
    let missing = send(reqwest::Client::new().get(path(&url, "none"))).await;
    assert_eq!(missing.status(), 404);
}

#[tokio::test]
async fn an_agent_reads_the_same_answer_with_the_problems_written_out() {
    let url = start(&[json!({"selector": "app=worker"})]).await;
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "workloads", "arguments": {"id": "service:s0"}}});
    let r = send(
        reqwest::Client::new()
            .post(format!("{url}/mcp"))
            .json(&call),
    )
    .await;
    let v: Value = r.json().await.unwrap();
    let result = &v["result"];
    assert_eq!(found(&result["structuredContent"]), ["east/shop/worker"]);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("(`kubernetes:east/shop/deployment/worker`): **degraded**, 1 of 2 ready"),
        "{text}"
    );
    assert!(text.contains("CrashLoopBackOff"), "{text}");
}

/// A portal whose `east` cluster is read by the connector in `fixtures/live-connector.sh`.
#[cfg(unix)]
async fn start_live(logs: Option<&str>) -> String {
    let mut document = portal();
    document["connectors"][1] = json!({"name": "east", "runtime": "in-image",
        "package": concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/live-connector.sh"),
        "records": ["kubernetes-workload"]});
    if let Some(logs) = logs {
        document["kinds"][0]["workloads"]["logs"] = json!(logs);
    }
    let selections = [
        json!({"selector": "team=a"}),
        json!({"selector": "app=api"}),
        Value::Null,
    ];
    let url = start_as(document, &selections).await;
    // Once its full read has replaced what the test stored for the cluster.
    for _ in 0..200 {
        let v = read(&url, "s0").await;
        if v["total"] == 1 && v["items"][0]["reads"][0] == "activity" {
            return url;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the connector did not register");
}

#[cfg(unix)]
async fn live(url: &str, id: &str, read: &str, query: &[(&str, &str)]) -> (u16, Value) {
    let request = reqwest::Client::new().get(format!("{}/{read}", path(url, id)));
    let r = send(request.query(query)).await;
    assert_eq!(r.headers()["cache-control"], "private, no-store");
    (r.status().as_u16(), r.json().await.unwrap())
}

#[cfg(unix)]
const OTTER: (&str, &str) = ("workload", "kubernetes:prod/shop/deployment/quiet-otter");

#[cfg(unix)]
#[tokio::test]
async fn a_live_read_asks_the_connector_about_a_workload_the_entity_shows() {
    let url = start_live(Some("public")).await;
    let (status, v) = live(&url, "s0", "activity", &[OTTER]).await;
    assert_eq!(status, 200, "{v}");
    let asked = &v["asked"];
    assert_eq!(asked["external_ids"], json!([OTTER.1]));
    assert_eq!(asked["read"], "activity");
    assert!(v["read_at"].is_string());

    let query = [
        OTTER,
        ("pod", "otter-1"),
        ("previous", "true"),
        ("lines", "7"),
    ];
    let (status, v) = live(&url, "s0", "logs", &query).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(
        v["asked"]["inputs"],
        json!({"pod": "otter-1", "container": "", "previous": true, "lines": 7})
    );

    // Another entity's workload, an entity that runs nowhere, and one that does not exist.
    for id in ["s1", "s2", "none"] {
        let (status, v) = live(&url, id, "activity", &[OTTER]).await;
        assert_eq!(status, 404, "{id}: {v}");
    }
    // The other cluster's connector is remote, which no process here can stand in for.
    let west = ("workload", "kubernetes:west/shop/deployment/api");
    let (status, v) = live(&url, "s1", "activity", &[west]).await;
    assert_eq!((status, &v["code"]), (409, &json!("not-live")), "{v}");
    let listed = read(&url, "s1").await;
    assert_eq!(listed["items"][0]["reads"], json!([]), "{listed}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_live_read_that_fails_says_what_a_reader_can_use_and_never_what_was_read() {
    let url = start_live(Some("public")).await;
    for (pod, want, says) in [
        ("gone", 404, "no longer has"),
        ("refused", 502, "the token may not"),
        ("broken", 502, "did not answer"),
        ("exits", 502, "did not answer"),
    ] {
        let (status, v) = live(&url, "s0", "logs", &[OTTER, ("pod", pod)]).await;
        assert_eq!(status, want, "{pod}: {v}");
        assert!(v["detail"].as_str().unwrap().contains(says), "{pod}: {v}");
        assert!(!v.to_string().contains("canary"), "{v}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn logs_are_off_until_the_rule_says_who_may_read_them() {
    for off in [None, Some("none")] {
        let url = start_live(off).await;
        assert!(read(&url, "s0").await["logs"].is_null());
        let (status, v) = live(&url, "s0", "logs", &[OTTER, ("pod", "otter-1")]).await;
        assert_eq!((status, &v["code"]), (403, &json!("logs-off")), "{v}");
        // Without them, an event's message may not quote a container either.
        let (_, v) = live(&url, "s0", "activity", &[OTTER]).await;
        assert_eq!(v["asked"]["inputs"], json!({"messages": "safe"}));
    }
    let url = start_live(Some("public")).await;
    assert_eq!(read(&url, "s0").await["logs"], true);
}
