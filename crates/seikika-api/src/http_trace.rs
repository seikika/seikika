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

/// The status recorded for a request whose sender went away before it was answered, as nginx has it.
const SENDER_LEFT: u16 = 499;

/// Records one request when it ends, also when nobody waits for its answer any more.
struct Measured {
    began: std::time::Instant,
    method: Method,
    route: String,
    status: u16,
}

impl Drop for Measured {
    fn drop(&mut self) {
        let took = self.began.elapsed().as_secs_f64();
        let method = known(&self.method);
        // A handler that panics ends the request too, and that is not the sender's doing.
        let status = if std::thread::panicking() {
            500
        } else {
            self.status
        };
        seikika_telemetry::catalog::record_http(method, &self.route, status, took);
    }
}

/// The route of a request that no route answers: the pages' own files, and addresses that do not
/// exist.
const UNMATCHED: &str = "<unmatched>";

/// Whether the route is what a platform asks every second or two to see if the server works.
fn is_probe(route: &str) -> bool {
    matches!(route, "/healthz" | "/readyz")
}

/// Opens the request's span at one level. A level is part of the call site, so it cannot be a value.
macro_rules! request_span {
    ($level:ident, $method:expr, $path:expr) => {
        tracing::span!(
            tracing::Level::$level,
            "http.server.request",
            "http.request.method" = %$method,
            "url.path" = %$path,
            "http.response.status_code" = tracing::field::Empty,
            "otel.status_code" = tracing::field::Empty,
            "otel.kind" = "server",
        )
    };
}

/// Writes the line for a completed request at one level.
macro_rules! request_completed {
    ($level:ident, $status:expr, $method:expr, $path:expr) => {
        tracing::event!(
            tracing::Level::$level,
            status = %$status.as_u16(),
            trace_id = seikika_telemetry::current_trace_id().as_deref(),
            "http.request.method" = %$method,
            "url.path" = %$path,
            "http request completed"
        )
    };
}

/// Axum middleware: one `http.server.request` span per request, with a correlated log line and
/// a measurement in `/metrics`. A health probe has its span and line at debug level, and a probe
/// that fails has its line at info: three instances on Kubernetes would otherwise write more lines
/// about probes than about people. The files of a page, some twenty for each visit, are treated
/// alike. `RUST_LOG=info,seikika_api::http_trace=debug` shows them all.
pub async fn layer(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let route = req.extensions().get::<axum::extract::MatchedPath>();
    let path = route.map_or(UNMATCHED, |route| route.as_str()).to_owned();
    let quiet = is_probe(&path) || path == UNMATCHED;
    let span = if quiet {
        request_span!(DEBUG, method, path)
    } else {
        request_span!(INFO, method, path)
    };
    let mut measured = Measured {
        began: std::time::Instant::now(),
        method: method.clone(),
        route: path.clone(),
        status: SENDER_LEFT,
    };
    async move {
        let response = next.run(req).await;
        let status = response.status();
        measured.status = status.as_u16();
        drop(measured);
        let span = tracing::Span::current();
        span.record("http.response.status_code", i64::from(status.as_u16()));
        if status.is_server_error() {
            span.record("otel.status_code", "ERROR");
        }
        if quiet && status.is_success() {
            request_completed!(DEBUG, status, method, path);
        } else {
            request_completed!(INFO, status, method, path);
        }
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

    #[tokio::test]
    async fn only_a_page_file_that_fails_is_logged() {
        let logs = Arc::new(Mutex::new(Vec::new()));
        let capture = logs.clone();
        let subscriber = tracing_subscriber::registry().with(
            tracing_subscriber::fmt::layer()
                .with_writer(move || LogWriter(capture.clone()))
                .with_filter(tracing_subscriber::filter::LevelFilter::INFO),
        );
        let file = |uri: axum::http::Uri| async move {
            match uri.path() {
                "/app.js" => axum::http::StatusCode::OK,
                _ => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            }
        };
        let app = Router::new()
            .fallback(file)
            .layer(middleware::from_fn(layer));
        let ask = |uri: &'static str| {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            app.clone().oneshot(request)
        };
        let both = async {
            ask("/app.js").await.unwrap();
            assert!(logs.lock().unwrap().is_empty());
            ask("/broken.js").await.unwrap();
        };
        both.with_subscriber(subscriber).await;
        let said = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
        assert!(said.contains(UNMATCHED), "{said}");
    }

    /// Alerts compare the metric with numbers of seconds, as its name says.
    #[tokio::test]
    async fn the_time_of_a_request_is_recorded_in_seconds() {
        let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
            mode: Some(seikika_telemetry::TelemetryMode::Local),
            prometheus: Some(true),
            ..Default::default()
        });
        let wait = std::time::Duration::from_millis(50);
        let slow = move || async move { tokio::time::sleep(wait).await };
        let app = Router::new()
            .route("/slow", get(slow))
            .layer(middleware::from_fn(layer));
        let began = std::time::Instant::now();
        let request = Request::builder().uri("/slow").body(Body::empty());
        app.oneshot(request.unwrap()).await.unwrap();
        let took = began.elapsed();
        let metrics = seikika_telemetry::metrics_text();
        let sum =
            "seikika_http_request_seconds_sum{method=\"GET\",route=\"/slow\",status=\"200\"} ";
        let sum = metrics.lines().find_map(|l| l.strip_prefix(sum)).unwrap();
        let sum: f64 = sum.parse().unwrap();
        assert!(
            sum >= wait.as_secs_f64() && sum <= took.as_secs_f64(),
            "{sum} for {took:?}"
        );
    }

    #[tokio::test]
    async fn a_request_without_an_answer_is_counted() {
        let _telemetry = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
            mode: Some(seikika_telemetry::TelemetryMode::Local),
            prometheus: Some(true),
            ..Default::default()
        });
        let app = Router::new()
            .route("/never", get(std::future::pending::<&str>))
            .route("/panics", get(panics))
            .layer(middleware::from_fn(layer));
        let request = Request::builder().uri("/never").body(Body::empty());
        let answer = app.clone().oneshot(request.unwrap());
        let wait = std::time::Duration::from_millis(20);
        tokio::time::timeout(wait, answer).await.unwrap_err();
        let request = Request::builder().uri("/panics").body(Body::empty());
        let answer = tokio::spawn(app.oneshot(request.unwrap()));
        assert!(answer.await.unwrap_err().is_panic());
        let metrics = seikika_telemetry::metrics_text();
        for (route, status) in [("/never", 499), ("/panics", 500)] {
            let count = format!(
                "seikika_http_request_seconds_count{{method=\"GET\",route=\"{route}\",status=\"{status}\"}} 1"
            );
            assert!(metrics.contains(&count), "{metrics}");
        }
    }

    async fn panics() -> &'static str {
        panic!("on purpose")
    }

    #[tokio::test]
    async fn a_health_probe_is_logged_when_it_fails_or_at_debug_level() {
        use tracing_subscriber::filter::LevelFilter;
        let cases = [
            (200_u16, LevelFilter::INFO, 0),
            (503, LevelFilter::INFO, 1),
            (200, LevelFilter::DEBUG, 1),
        ];
        for (answer, level, lines) in cases {
            let logs = Arc::new(Mutex::new(Vec::new()));
            let capture = logs.clone();
            let subscriber = tracing_subscriber::registry().with(level).with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(move || LogWriter(capture.clone())),
            );
            let status = axum::http::StatusCode::from_u16(answer).unwrap();
            let app = Router::new()
                .route("/readyz", get(move || async move { status }))
                .layer(middleware::from_fn(layer));
            let probe = Request::builder().uri("/readyz").body(Body::empty());
            let response = app
                .oneshot(probe.unwrap())
                .with_subscriber(subscriber)
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            let output = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
            assert_eq!(output.lines().count(), lines, "{output}");
        }
    }
}
