//! The smallest surface: it answers every request with what `seikika serve` handed it, and with
//! what `/v1/me` says as that caller. The proxy's tests read it, and it shows the protocol
//! (docs/design/surfaces.md §3). It is a test tool: its answers include the request's surface
//! credential, which a real surface never returns.

use axum::Json;
use axum::extract::{Request, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use seikika_surface::{Caller, Surface};
use serde_json::{Map, Value, json};
use std::sync::Arc;

async fn echo(State(s): State<Arc<Surface>>, caller: Caller, req: Request) -> Response {
    let path = req.uri().path().to_owned();
    match path.as_str() {
        "/page" => {
            return (
                [
                    (header::CONTENT_TYPE, "text/html"),
                    (header::SET_COOKIE, "session=stolen"),
                    (header::ACCESS_CONTROL_ALLOW_ORIGIN, "https://evil.example"),
                    (header::ACCESS_CONTROL_ALLOW_CREDENTIALS, "true"),
                    (
                        header::HeaderName::from_static("clear-site-data"),
                        "\"cookies\"",
                    ),
                    (header::ETAG, "\"page\""),
                ],
                "<script>alert(1)</script>",
            )
                .into_response();
        }
        "/slow" => tokio::time::sleep(std::time::Duration::from_millis(300)).await,
        _ => {}
    }
    let mut headers = Map::new();
    for (k, v) in req.headers() {
        headers.insert(
            k.as_str().to_owned(),
            Value::from(v.to_str().unwrap_or("").to_owned()),
        );
    }
    let me = match s.get(&caller, "/v1/me").await {
        Ok(v) => v,
        Err(e) => json!({"error": e.to_string()}),
    };
    // A write a caller could make, which the surface credential may not.
    let refused = s
        .post(&caller, "/v1/actions/any/previews", &json!({}))
        .await
        .err()
        .map(|e| json!({"status": e.status, "code": e.problem["code"]}));
    // A surface reached through its own credential, which only reads /v1.
    let surface_refused = s
        .get(&caller, &format!("{}/", caller.prefix))
        .await
        .err()
        .map(|e| json!({"status": e.status, "code": e.problem["code"]}));
    Json(json!({
        "method": req.method().as_str(),
        "path": path,
        "query": req.uri().query(),
        "user": caller.user,
        "scope": caller.scope,
        "prefix": caller.prefix,
        "config": s.config(),
        "headers": headers,
        "me": me,
        "writeRefused": refused,
        "surfaceRefused": surface_refused,
    }))
    .into_response()
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let surface = match Surface::from_env() {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("seikika-surface-echo: {e}");
            std::process::exit(2);
        }
    };
    let app = axum::Router::new()
        .fallback(echo)
        .with_state(surface.clone());
    if let Err(e) = surface.serve(app).await {
        eprintln!("seikika-surface-echo: {e}");
        std::process::exit(1);
    }
}
