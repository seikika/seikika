//! What an OpenTelemetry collector receives is what was recorded.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Set in the process that plays the portal.
const PORTAL: &str = "SEIKIKA_TEST_OTLP_PORTAL";

#[test]
fn a_collector_receives_the_recorded_values() {
    if std::env::var_os(PORTAL).is_some() {
        return portal();
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let endpoint = format!("http://{}", listener.local_addr().expect("its address"));
    let (sender, metrics) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let sender = sender.clone();
            std::thread::spawn(move || collect(stream, &sender));
        }
    });

    // The exporter reads its settings from the environment, so the portal is a process of its own.
    let output = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "a_collector_receives_the_recorded_values"])
        .env(PORTAL, "1")
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint)
        .env("OTEL_EXPORTER_OTLP_PROTOCOL", "http/protobuf")
        // Leave the only export to the shutdown.
        .env("OTEL_METRIC_EXPORT_INTERVAL", "600000")
        .env("NO_PROXY", "127.0.0.1")
        .stdin(Stdio::null())
        .output()
        .expect("run the portal");
    assert!(output.status.success(), "{output:?}");

    let body = metrics
        .recv_timeout(Duration::from_secs(10))
        .expect("an export of metrics");
    let has = |bytes: &[u8]| body.windows(bytes.len()).any(|window| window == bytes);
    for name in [
        "seikika_ingest_records_total",
        "seikika_ingest_batches_total",
        "seikika_snapshot_lag_seconds",
    ] {
        assert!(has(name.as_bytes()), "no {name}");
    }
    assert!(has(&count(7_000_003 + 40)), "the records of both batches");
    assert!(has(&count(2)), "two batches");
    assert!(has(&gauge(12.625)), "the last lag");
}

/// Record two batches and a lag, then flush by dropping the guard.
fn portal() {
    let guard = seikika_telemetry::init(seikika_telemetry::TelemetryOptions {
        mode: Some(seikika_telemetry::TelemetryMode::Ci),
        service_name: Some("seikika-otlp-test".into()),
        ..Default::default()
    })
    .expect("init");
    assert!(guard.otlp_enabled());
    seikika_telemetry::catalog::record_ingest(7_000_003);
    seikika_telemetry::catalog::record_ingest(40);
    seikika_telemetry::catalog::set_snapshot_lag(99.0);
    seikika_telemetry::catalog::set_snapshot_lag(12.625);
}

/// `NumberDataPoint.as_int`: field 6, eight bytes.
fn count(value: i64) -> Vec<u8> {
    [&[0x31][..], &value.to_le_bytes()].concat()
}

/// `NumberDataPoint.as_double`: field 4, eight bytes.
fn gauge(value: f64) -> Vec<u8> {
    [&[0x21][..], &value.to_le_bytes()].concat()
}

/// Answer every request on this connection and pass on the bodies sent to `/v1/metrics`.
fn collect(stream: TcpStream, metrics: &mpsc::Sender<Vec<u8>>) {
    let mut reader = BufReader::new(stream);
    loop {
        let mut request = String::new();
        if reader.read_line(&mut request).unwrap_or(0) == 0 {
            return;
        }
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).expect("a header");
            let header = header.trim().to_ascii_lowercase();
            if header.is_empty() {
                break;
            }
            if let Some(value) = header.strip_prefix("content-length:") {
                length = value.trim().parse().expect("a length");
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("the body");
        if request.starts_with("POST /v1/metrics ") {
            let _ = metrics.send(body);
        }
        let answer =
            "HTTP/1.1 200 OK\r\ncontent-type: application/x-protobuf\r\ncontent-length: 0\r\n\r\n";
        if reader.get_mut().write_all(answer.as_bytes()).is_err() {
            return;
        }
    }
}
