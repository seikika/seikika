//! The test suite's stand-in Backstage catalog as a server, for the acceptance script and the
//! worked example: `cargo run -p seikika-connector-backstage --example mock-backstage -- [PORT]
//! [FIXTURE]`. It prints its base URL and serves the entities in FIXTURE (`{"items": [...]}`, as
//! `GET /entities/by-query` answers), by default those a real catalog-backend 4.0.6 served. The
//! token is `backstage-canary-token-5d1e7b`.

#[path = "../tests/common/mock.rs"]
mod mock;

use std::sync::{Arc, Mutex};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let catalog = match std::env::args().nth(2) {
        Some(path) => std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| mock::Catalog::from_fixture(&t))
            .unwrap_or_else(|e| panic!("{path}: {e}")),
        None => mock::Catalog::seeded(),
    };
    let state = Arc::new(Mutex::new(catalog));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind");
    println!("http://{}", listener.local_addr().expect("address"));
    axum::serve(listener, mock::router(state))
        .await
        .expect("serve");
}
