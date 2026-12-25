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
    let document = portal();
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
        seikika_api::Config::default(),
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
        text.contains("Deployment `shop/worker` in east: **degraded**, 1 of 2 ready"),
        "{text}"
    );
    assert!(text.contains("CrashLoopBackOff"), "{text}");
}
