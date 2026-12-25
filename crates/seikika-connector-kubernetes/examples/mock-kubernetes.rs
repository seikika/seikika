//! The test suite's stand-in Kubernetes API server, for the acceptance script:
//! `cargo run -p seikika-connector-kubernetes --example mock-kubernetes -- [PORT]`. It prints its
//! URL and serves the recorded objects. The token is `kubernetes-canary-token-51d0`.

#[path = "../tests/common/mock.rs"]
mod mock;

use std::sync::{Arc, Mutex};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let state = Arc::new(Mutex::new(mock::Cluster::recorded()));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind");
    println!("http://{}", listener.local_addr().expect("address"));
    axum::serve(listener, mock::router(state))
        .await
        .expect("serve");
}
