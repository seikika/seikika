//! What a metric of a running portal means. The recorders have their own test in
//! `seikika-telemetry`; here the portal chooses the number, and an alert compares it.

use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower::ServiceExt as _;

async fn ask(state: &Arc<seikika_api::AppState>, request: Request<Body>) -> (u16, String) {
    let router = seikika_api::routes::router(state.clone());
    let answer = router.oneshot(request).await.unwrap();
    let status = answer.status().as_u16();
    let bytes = to_bytes(answer.into_body(), 1 << 20).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn a_connectors_lag_and_its_allowed_age_are_in_seconds() {
    let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: Some(seikika_telemetry::TelemetryMode::Local),
        prometheus: Some(true),
        ..Default::default()
    });
    let document = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "lag", "owner": "group:platform", "seikika": "0.21"},
        "connectors": [{"name": "things", "package": "builtin:git-files", "runtime": "remote",
            "records": ["thing"], "freshness": {"thing": "2m"}}],
        "kinds": [{"name": "Thing", "identityFrom": ["connector:things"],
            "fields": {"title": {"type": "string"}}, "sources": {"default": ["connector:things"]},
            "map": [{"from": "things/thing", "id": "'thing:' + record.name",
                "set": "{'title': record.name}"}]}],
    });
    let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
    assert!(problems.is_empty(), "{problems:?}");
    let store = seikika_store::SharedMem(Mutex::new(seikika_store::MemStore::new()));
    let config = seikika_api::Config::default();
    let state = seikika_api::app_state(manifest.unwrap(), &document, Arc::new(store), None, config);

    let register = json!([{"type": "register", "connector": "things", "version": "1",
        "instance": "i", "capabilities": {"resync": ["thing"]}}]);
    let read_all = json!([
        {"type": "open", "command_id": "cmd_read1", "command": "resync", "kinds": ["thing"]},
        {"type": "snapshot_complete", "command_id": "cmd_read1", "kind": "thing"},
        {"type": "complete", "command_id": "cmd_read1", "status": "succeeded"},
    ]);
    let before = Instant::now();
    for batch in [register, read_all] {
        let ingest = Request::post("/v1/ingest")
            .header("x-seikika-user", "push")
            .header("x-seikika-connector", "things")
            .header("content-type", "application/json")
            .body(Body::from(batch.to_string()));
        let (status, said) = ask(&state, ingest.unwrap()).await;
        assert!((200..300).contains(&status), "{status} {said}");
    }
    let read = Instant::now();
    tokio::time::sleep(Duration::from_millis(2100)).await;

    let waited = read.elapsed().as_secs();
    let scrape = Request::get("/metrics").body(Body::empty()).unwrap();
    let (_, text) = ask(&state, scrape).await;
    // The portal rounds the time of the read and the present to whole seconds.
    let longest = before.elapsed().as_secs() + 1;
    let value = |metric: &str| -> u64 {
        let series = format!("{metric}{{connector=\"things\",kind=\"thing\"}} ");
        let found = text.lines().find_map(|l| l.strip_prefix(&series));
        found
            .unwrap_or_else(|| panic!("no {series}:\n{text}"))
            .parse()
            .unwrap()
    };
    let lag = value("seikika_connector_lag_seconds");
    assert!(
        (waited..=longest).contains(&lag),
        "{lag}, not {waited} to {longest}"
    );
    assert_eq!(value("seikika_connector_freshness_seconds"), 120);
}
