//! `tracing` subscriber: JSON/pretty fmt + optional OTel bridge.

use crate::init::{TelemetryMode, TelemetryOptions};
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use std::io::IsTerminal;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

pub(crate) struct TraceStack {
    pub tracer_provider: Option<SdkTracerProvider>,
    pub logger_provider: Option<SdkLoggerProvider>,
}

/// `filter` with the audit log in it. Fewer log lines, as with `RUST_LOG=warn`, does not mean less
/// of an audit; a filter that names the target decides for itself.
fn with_audit(filter: EnvFilter) -> EnvFilter {
    if filter.to_string().contains(crate::AUDIT) {
        return filter;
    }
    match format!("{}=info", crate::AUDIT).parse() {
        Ok(audit) => filter.add_directive(audit),
        Err(_) => filter,
    }
}

pub(crate) fn install_subscriber(
    mode: TelemetryMode,
    opts: &TelemetryOptions,
    tracer_provider: Option<SdkTracerProvider>,
    logger_provider: Option<SdkLoggerProvider>,
) -> TraceStack {
    let filter = with_audit(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(match mode {
            TelemetryMode::Local => "info",
            TelemetryMode::Ci | TelemetryMode::Prod => "info",
        })
    }));

    let json = match opts.log_format.as_deref() {
        Some("pretty") => false,
        Some("json") => true,
        _ => {
            matches!(mode, TelemetryMode::Ci | TelemetryMode::Prod)
                || std::env::var("SEIKIKA_LOG_FORMAT")
                    .map(|v| v.eq_ignore_ascii_case("json"))
                    .unwrap_or(false)
        }
    };

    // Always stderr so structured CLI stdout (describe, report -o json, MCP) stays pure JSON.
    let fmt_layer = if json {
        tracing_subscriber::fmt::layer()
            .json()
            .with_writer(std::io::stderr)
            .with_current_span(true)
            .with_span_list(false)
            .with_target(true)
            .boxed()
    } else {
        // Colour codes make a log file hard to read and to search.
        let plain = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        tracing_subscriber::fmt::layer()
            .with_ansi(std::io::stderr().is_terminal() && !plain)
            .with_writer(std::io::stderr)
            .with_target(true)
            .boxed()
    };

    let mut layers = vec![fmt_layer];

    if let Some(ref provider) = tracer_provider {
        let tracer = provider.tracer("seikika");
        layers.push(tracing_opentelemetry::layer().with_tracer(tracer).boxed());
    }

    if let Some(ref provider) = logger_provider {
        layers.push(
            opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge::new(provider)
                .boxed(),
        );
    }

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(layers)
        .try_init();

    TraceStack {
        tracer_provider,
        logger_provider,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fewer_log_lines_do_not_mean_less_of_the_audit_log() {
        let shown = |filter: &str| with_audit(EnvFilter::new(filter)).to_string();
        assert!(shown("warn").contains("seikika::audit=info"));
        assert_eq!(shown("warn,seikika::audit=off").matches("audit").count(), 1);
    }
}
