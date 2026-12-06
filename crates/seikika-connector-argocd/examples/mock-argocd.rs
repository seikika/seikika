//! The test suite's stand-in Argo CD as a server, for `seikika run` and the worked example:
//! `cargo run -p seikika-connector-argocd --example mock-argocd -- [PORT]`. It prints its URL, seeds
//! three applications, and plays the application controller every 500 ms. The token is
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
    let state = Arc::new(Mutex::new(mock::Argo::seeded()));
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
