//! The test suite's stand-in for the tools in `packages/tools`, for the acceptance script:
//! `cargo run -p seikika-connector-http --example mock-tools -- [PORT]`. It prints its URL and
//! serves each tool under its name, such as `/sonarqube`.

#[path = "../tests/common/mock.rs"]
mod mock;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("bind");
    println!("http://{}", listener.local_addr().expect("address"));
    axum::serve(listener, mock::router(mock::Tools::recorded()))
        .await
        .expect("serve");
}
