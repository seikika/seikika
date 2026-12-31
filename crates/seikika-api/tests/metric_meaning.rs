//! What a metric of a running portal means. The recorders have their own test in
//! `seikika-telemetry`; here the portal chooses the number, and an alert compares it.

use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde_json::{Value, json};
use std::collections::BTreeMap;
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

async fn ingest(state: &Arc<seikika_api::AppState>, batch: Value) -> Value {
    let request = Request::post("/v1/ingest")
        .header("x-seikika-user", "push")
        .header("x-seikika-connector", "things")
        .header("content-type", "application/json")
        .body(Body::from(batch.to_string()));
    let (status, said) = ask(state, request.unwrap()).await;
    assert!((200..300).contains(&status), "{status} {said}");
    serde_json::from_str(&said).unwrap()
}

async fn metric(state: &Arc<seikika_api::AppState>, series: &str) -> f64 {
    let scrape = Request::get("/metrics").body(Body::empty()).unwrap();
    let (_, text) = ask(state, scrape).await;
    let start = format!("{series} ");
    let found = text.lines().find_map(|l| l.strip_prefix(&start));
    let found = found.unwrap_or_else(|| panic!("no {series}:\n{text}"));
    found.parse().unwrap()
}

/// When a kind is read again, in the words of a manifest and in seconds.
const AGES: [(&str, &str, f64); 4] = [
    ("thing", "90s", 90.0),
    ("minutes", "2m", 120.0),
    ("hours", "1h", 3600.0),
    ("days", "1d", 86_400.0),
];

/// One test, because the metrics belong to the process.
#[tokio::test]
async fn lags_and_ages_are_in_seconds() {
    let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: Some(seikika_telemetry::TelemetryMode::Local),
        prometheus: Some(true),
        ..Default::default()
    });
    let freshness: BTreeMap<_, _> = AGES.iter().map(|(kind, age, _)| (kind, age)).collect();
    let document = json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "lag", "owner": "group:platform", "seikika": "0.21"},
        "connectors": [{"name": "things", "package": "builtin:git-files", "runtime": "remote",
            "records": AGES.map(|(kind, ..)| kind), "freshness": freshness}],
        "kinds": [{"name": "Thing", "identityFrom": ["connector:things"],
            "fields": {"title": {"type": "string"}}, "sources": {"default": ["connector:things"]},
            "map": [{"from": "things/thing", "id": "'thing:' + record.name",
                "set": "{'title': record.name}"}]}],
    });
    let (manifest, problems) = seikika_model::validate_manifest(&document, "seikika.yaml");
    assert!(problems.is_empty(), "{problems:?}");
    let store = seikika_store::SharedMem(Mutex::new(seikika_store::MemStore::new()));
    let config = seikika_api::Config {
        // While records keep coming, the portal stays behind them for this long.
        debounce: Duration::from_secs(1),
        max_lag: Duration::from_secs(60),
        ..Default::default()
    };
    let state = seikika_api::app_state(manifest.unwrap(), &document, Arc::new(store), None, config);
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(0, Duration::from_secs(20)).await.unwrap();

    ingest(
        &state,
        json!([{"type": "register", "connector": "things", "version": "1", "instance": "i",
            "capabilities": {"resync": ["thing"]}}]),
    )
    .await;
    let mut batch = vec![
        json!({"type": "open", "command_id": "cmd_read1", "command": "resync", "kinds": ["thing"]}),
    ];
    // Enough of them that deriving the catalog takes some milliseconds.
    batch.extend((0..2000).map(|n| {
        json!({"type": "record", "command_id": "cmd_read1", "kind": "thing",
            "externalId": format!("thing:{n}"), "data": {"name": format!("t{n}")}})
    }));
    batch.push(json!({"type": "snapshot_complete", "command_id": "cmd_read1", "kind": "thing"}));
    batch.push(json!({"type": "complete", "command_id": "cmd_read1", "status": "succeeded"}));
    let before = Instant::now();
    ingest(&state, Value::from(batch)).await;
    let read = Instant::now();

    // The first of these may still find a portal that publishes at once.
    let mut version = 0;
    for n in 0..30 {
        let record = json!([{"type": "record", "kind": "thing", "externalId": format!("thing:more-{n}"),
            "data": {"name": format!("more-{n}")}}]);
        let taken = ingest(&state, record).await;
        version = taken["input_version"].as_u64().unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let waited = read.elapsed().as_secs_f64();
    let behind = metric(&state, "seikika_snapshot_lag_seconds").await;
    let longest = before.elapsed().as_secs_f64();
    assert!(
        behind > waited / 3.0 && behind <= longest,
        "{behind}, not about {waited}"
    );

    let published = state.wait_for(version, Duration::from_secs(20)).await;
    published.unwrap();
    let took = metric(&state, "seikika_recompute_seconds").await;
    let longest = before.elapsed().as_secs_f64();
    assert!(took > 0.0 && took <= longest, "{took} after {longest}");
    let published = Instant::now();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let waited = published.elapsed().as_secs_f64();
    let age = metric(&state, "seikika_snapshot_age_seconds").await;
    let longest = before.elapsed().as_secs_f64();
    assert!(
        age >= waited && age <= longest,
        "{age}, not {waited} to {longest}"
    );

    let waited = read.elapsed().as_secs_f64().floor();
    let lag = "seikika_connector_lag_seconds{connector=\"things\",kind=\"thing\"}";
    let lag = metric(&state, lag).await;
    // The portal rounds the time of the read and the present to whole seconds.
    let longest = before.elapsed().as_secs_f64() + 1.0;
    assert!(
        lag >= waited && lag <= longest,
        "{lag}, not {waited} to {longest}"
    );
    for (kind, word, seconds) in AGES {
        let allowed =
            format!("seikika_connector_freshness_seconds{{connector=\"things\",kind=\"{kind}\"}}");
        assert_eq!(metric(&state, &allowed).await, seconds, "{word}");
    }
}
