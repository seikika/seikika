//! HTTP request spans for OTLP (design §4.1 / testbed rubric).

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use tracing::Instrument;

/// The method as a metric label: a client can invent others without end.
fn known(method: &Method) -> &str {
    const KNOWN: [Method; 7] = [
        Method::GET,
        Method::HEAD,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
        Method::OPTIONS,
    ];
    if KNOWN.contains(method) {
        method.as_str()
    } else {
        "other"
    }
}

/// Axum middleware: one `http.server.request` span per request, with a correlated log line and
/// a measurement in `/metrics`.
pub async fn layer(req: Request, next: Next) -> Response {
    let began = std::time::Instant::now();
    let method = req.method().clone();
    let path = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|route| route.as_str())
        .unwrap_or("<unmatched>")
        .to_owned();
    let span = tracing::info_span!(
        "http.server.request",
        "http.request.method" = %method,
        "url.path" = %path,
        "http.response.status_code" = tracing::field::Empty,
        "otel.status_code" = tracing::field::Empty,
        "otel.kind" = "server",
    );
    async move {
        let response = next.run(req).await;
        let status = response.status();
        let took = began.elapsed().as_secs_f64();
        seikika_telemetry::catalog::record_http(known(&method), &path, status.as_u16(), took);
        let span = tracing::Span::current();
        span.record("http.response.status_code", i64::from(status.as_u16()));
        if status.is_server_error() {
            span.record("otel.status_code", "ERROR");
        }
        // Probes come every few seconds and hide what else the log says. `/metrics` counts them.
        if matches!(path.as_str(), "/healthz" | "/readyz") {
            return response;
        }
        let trace_id = seikika_telemetry::current_trace_id();
        tracing::info!(
            status = %status.as_u16(),
            trace_id = trace_id.as_deref(),
            "http.request.method" = %method,
            "url.path" = %path,
            "http request completed"
        );
        response
    }
    .instrument(span)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Router,
        body::{Body, to_bytes},
        middleware,
        routing::get,
    };
    use opentelemetry::trace::TracerProvider as _;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt as _;
    use tracing::instrument::WithSubscriber as _;
    use tracing_subscriber::prelude::*;

    struct LogWriter(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for LogWriter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_health_probe_leaves_no_line_in_the_log() {
        let logs = Arc::new(Mutex::new(Vec::new()));
        let capture = logs.clone();
        let subscriber = tracing_subscriber::registry()
            .with(tracing_subscriber::fmt::layer().with_writer(move || LogWriter(capture.clone())));
        let app = Router::new()
            .route("/readyz", get(|| async { "ready" }))
            .route("/v1/me", get(|| async { "me" }))
            .layer(middleware::from_fn(layer));
        async {
            for path in ["/readyz", "/v1/me"] {
                let request = Request::builder().uri(path).body(Body::empty()).unwrap();
                let response = app.clone().oneshot(request).await.unwrap();
                assert_eq!(response.status().as_u16(), 200);
            }
        }
        .with_subscriber(subscriber)
        .await;
        let output = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
        assert!(output.contains("/v1/me"), "{output}");
        assert!(!output.contains("/readyz"), "{output}");
    }

    #[tokio::test]
    async fn request_completion_log_matches_the_active_trace() {
        let logs = Arc::new(Mutex::new(Vec::new()));
        let capture = logs.clone();
        let provider = SdkTracerProvider::builder().build();
        let subscriber = tracing_subscriber::registry()
            .with(tracing_opentelemetry::layer().with_tracer(provider.tracer("http-test")))
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(move || LogWriter(capture.clone())),
            );
        let app = Router::new()
            .route(
                "/entities/{id}",
                get(|| async {
                    seikika_telemetry::current_trace_id().expect("request has an OTel trace")
                }),
            )
            .layer(middleware::from_fn(layer));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/entities/test-identifier")
                    .body(Body::empty())
                    .unwrap(),
            )
            .with_subscriber(subscriber)
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 200);
        let body = to_bytes(response.into_body(), 32).await.unwrap();
        let trace_id = std::str::from_utf8(&body).unwrap();
        assert_eq!(trace_id.len(), 32);

        let output = logs.lock().unwrap();
        assert!(
            !std::str::from_utf8(&output)
                .unwrap()
                .contains("test-identifier")
        );
        let completion = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("valid JSON log"))
            .find(|event| event["fields"]["message"] == "http request completed")
            .expect("request completion event");
        assert_eq!(completion["fields"]["trace_id"], trace_id);
        assert_eq!(completion["fields"]["status"], "200");
        assert_eq!(completion["fields"]["url.path"], "/entities/{id}");
    }
}
