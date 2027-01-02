//! Exercise the executable a user gets, including negative capability boundaries.
use std::process::Command;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_seikika"));
    for name in [
        "SEIKIKA_URL",
        "SEIKIKA_AS",
        "SEIKIKA_SQL_ENGINE",
        "SEIKIKA_TELEMETRY",
        "OTEL_EXPORTER_OTLP_ENDPOINT",
    ] {
        cmd.env_remove(name);
    }
    cmd.env("SEIKIKA_TOKEN", "hidden-distribution-test")
        .env("NO_PROXY", "*");
    cmd
}

#[test]
fn help_and_parser_agree_on_the_installed_commands() {
    let help = cli().arg("--help").output().unwrap();
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    let portal = cfg!(feature = "portal");
    let client = portal || cfg!(feature = "client");
    for (name, present) in [
        ("sql", true),
        ("init", portal),
        ("serve", portal),
        ("install", portal),
        ("validate", portal),
        ("doctor", portal),
        ("report", portal),
        ("campaign", client),
        ("mcp", client),
        ("describe", client),
    ] {
        assert_eq!(
            text.lines()
                .any(|line| line.split_whitespace().next() == Some(name)),
            present,
            "{name}"
        );
        let output = cli().args([name, "--help"]).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(if present { 0 } else { 2 }),
            "{name}"
        );
        for stream in [&output.stderr, &output.stdout] {
            assert!(!String::from_utf8_lossy(stream).contains("hidden-distribution-test"));
        }
        if !present && client {
            assert!(String::from_utf8_lossy(&output.stderr).contains("default Seikika CLI"));
        }
    }
}

#[test]
fn version_distinguishes_the_client_and_keeps_the_default_pin() {
    let output = cli().arg("--version").output().unwrap();
    assert!(output.status.success());
    let version = format!("seikika {}", env!("CARGO_PKG_VERSION"));
    let label = if cfg!(feature = "portal") {
        if cfg!(feature = "datafusion-engine") {
            " (+datafusion)"
        } else {
            ""
        }
    } else if cfg!(feature = "client") {
        " (remote client)"
    } else {
        " (SQL only)"
    };
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("{version}{label}")
    );
    let short = cli().arg("-V").output().unwrap();
    assert_eq!(String::from_utf8(short.stdout).unwrap().trim(), version);
}

#[cfg(all(feature = "client", not(feature = "portal")))]
#[test]
fn remote_campaign_never_falls_through_to_a_local_run() {
    let result = cli().args(["campaign", "--portal", "."]).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("--portal"));
}

#[cfg(all(feature = "client", not(feature = "portal")))]
#[test]
fn explicit_exporter_requests_need_the_full_distribution() {
    let result = cli()
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:1")
        .arg("mcp")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("default Seikika CLI"));
}
