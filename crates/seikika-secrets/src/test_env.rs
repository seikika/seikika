//! Environment for secret-config tests.
//!
//! `std::env::set_var` is unsafe, and this workspace forbids unsafe code.
//! Each test spawns one child of the test binary with `Command::env`, which
//! only changes the child's environment. A test calls [`probe`] once.

use std::process::Command;

const CLEARED: &[&str] = &[
    "SEIKIKA_SECRETS_CONFIG",
    "SEIKIKA_SECRETS_DIR",
    "SEIKIKA_SECRETS_REQUIRED",
    "SEIKIKA_SECRETS_REFS",
    "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES",
    "SEIKIKA_VAULT_ADDR",
    "VAULT_ADDR",
    "SEIKIKA_VAULT_MOUNT",
    "SEIKIKA_VAULT_PREFIX",
    "SEIKIKA_VAULT_SECRETS_MAP",
    "SEIKIKA_GCP_SECRETS_PROJECT",
    "GOOGLE_CLOUD_PROJECT",
    "SEIKIKA_GCP_SECRETS_ENDPOINT",
    "SEIKIKA_GCP_SECRETS_MAP",
    "SEIKIKA_AWS_SECRETS_ENABLE",
    "SEIKIKA_AWS_SECRETS_ENDPOINT",
    "SEIKIKA_AWS_REGION",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "SEIKIKA_AWS_SECRETS_MAP",
    "SEIKIKA_AZURE_KEY_VAULT_URL",
    "SEIKIKA_AZURE_KEY_VAULT_ENDPOINT",
    "SEIKIKA_AZURE_SECRETS_MAP",
    "SEIKIKA_SECRET_MY_SECRET",
    "SEIKIKA_ENV_PROBE",
];

pub(crate) fn probe(vars: &[(&str, &str)], body: fn()) {
    let name = std::thread::current()
        .name()
        .expect("libtest names the test thread")
        .to_owned();
    if std::env::var("SEIKIKA_SECRETS_PROBE").ok().as_deref() == Some(name.as_str()) {
        body();
        return;
    }
    let mut cmd = Command::new(std::env::current_exe().expect("test binary"));
    cmd.arg(&name)
        .arg("--exact")
        .arg("--test-threads=1")
        .env_remove("SEIKIKA_SECRETS_PROBE");
    for key in CLEARED {
        cmd.env_remove(key);
    }
    cmd.env("SEIKIKA_SECRETS_PROBE", &name);
    for (key, value) in vars {
        cmd.env(key, value);
    }
    let output = cmd.output().expect("spawn test child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "child {name} failed\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "child {name} did not run one test\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}
