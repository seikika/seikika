//! The test suite's stand-in Argo CD as a server, for `seikika run` and the worked example:
//! `cargo run -p seikika-connector-argocd --example mock-argocd -- [PORT]`. It prints its URL, seeds
//! four applications, one of them without a health status, and plays the application controller every 500 ms. The token is
//! `argocd-canary-token-7f3a9c`.

#[path = "../tests/common/mock.rs"]
mod mock;

use std::sync::{Arc, Mutex};
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let mut argo = mock::Argo::seeded();
    let mut starting = mock::app("argocd", "shop", "default", "Synced", "");
    starting["status"]["health"] = serde_json::json!({});
    starting["metadata"]["labels"] = serde_json::json!({"team": "payments"});
    argo.put(starting);
    let state = Arc::new(Mutex::new(argo));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind");
    println!("http://{}", listener.local_addr().expect("address"));
    let ticker = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            ticker.lock().expect("state").tick();
        }
    });
    axum::serve(listener, mock::router(state))
        .await
        .expect("serve");
}
