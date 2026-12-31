//! Capabilities' reads that can cost as much as the catalog is large take turns with the server's.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

#[tokio::test]
async fn a_search_takes_a_turn_of_its_caller() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let source = seikika_model::load::load(&root).unwrap();
    let (manifest, problems) = seikika_model::validate_manifest(&source.document, "seikika.yaml");
    assert!(problems.is_empty(), "{problems:?}");
    let store = seikika_store::load_fixtures(&root).unwrap();
    let state = seikika_api::app_state(
        manifest.unwrap(),
        &source.document,
        Arc::new(seikika_store::SharedMem(Mutex::new(store))),
        None,
        seikika_api::Config {
            capabilities: seikika_serve::server::capabilities(),
            ..Default::default()
        },
    );
    tokio::spawn(state.clone().run_snapshot_loop());
    state.wait_for(1, Duration::from_secs(20)).await.unwrap();

    tokio::time::pause();
    let limit = state.config.filter_page;
    let mut costly = state.turns.start("user:ann", limit).await.unwrap();
    costly.ask(1_000_000);
    // As many as she may have, all of them waiting for permissions.
    let mut hers = Vec::new();
    while let Ok(mut turn) = state.turns.start("user:ann", limit).await {
        turn.ask(1);
        hers.push(turn);
    }
    for path in ["/v1/search?q=x", "/v1/docs"] {
        let get = async |user: &str| {
            let request = axum::http::Request::get(path).header("x-seikika-user", user);
            let request = request.body(axum::body::Body::empty()).unwrap();
            let router = seikika_api::routes::router(state.clone());
            router.oneshot(request).await.unwrap().status().as_u16()
        };
        assert_eq!((get("ann").await, get("bob").await), (429, 200), "{path}");
    }
    // The page's reads take one turn, alone or as a group.
    let home = r#"{"operationName":"PortalHome"}"#;
    for body in [home.to_owned(), format!("[{home}]")] {
        let post = async |user: &str| {
            let request = axum::http::Request::post("/v1/graphql")
                .header("content-type", "application/json")
                .header("x-seikika-user", user);
            let request = request.body(axum::body::Body::from(body.clone())).unwrap();
            let router = seikika_api::routes::router(state.clone());
            router.oneshot(request).await.unwrap().status().as_u16()
        };
        assert_eq!((post("ann").await, post("bob").await), (429, 200), "{body}");
    }
}
