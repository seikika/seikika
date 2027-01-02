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
    let local = cfg!(feature = "local");
    let server = cfg!(feature = "server");
    let packages = cfg!(feature = "packages");
    let client = cfg!(feature = "client");
    let lite = !client && !server && !packages;
    for (name, present) in [
        ("sql", lite || client),
        ("serve", server),
        ("push", server),
        ("token", server),
        ("install", packages),
        ("template", packages),
        ("vendor", packages),
        ("report", local),
        ("validate", local),
        ("doctor", local),
        ("campaign", client),
        ("mcp", client),
        ("describe", !lite),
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
        if !present && !lite {
            assert!(String::from_utf8_lossy(&output.stderr).contains("Standard"));
        }
    }
}

#[test]
fn only_server_exposes_database_connections() {
    for subcommand in ["migrate", "verify", "check", "guard"] {
        let present = cfg!(feature = "server")
            || (cfg!(feature = "local") && matches!(subcommand, "check" | "guard"));
        let output = cli()
            .args(["contract", subcommand, "--help"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(if present { 0 } else { 2 }),
            "{subcommand}"
        );
    }
}

#[cfg(all(feature = "client", not(feature = "local")))]
#[test]
fn remote_campaign_never_falls_through_to_a_local_run() {
    let result = cli().args(["campaign", "--portal", "."]).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("--portal"));
}

#[cfg(all(feature = "client", not(feature = "server")))]
#[test]
fn explicit_exporter_requests_need_the_full_distribution() {
    let result = cli()
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:1")
        .arg("mcp")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Standard"));
}
