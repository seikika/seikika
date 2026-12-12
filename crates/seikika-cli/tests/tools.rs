//! Verify portal tool installation and configuration through the public CLI.

use std::path::Path;
use std::process::Command;

fn seikika(args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .env("PATH", "/nonexistent") // no installer and no tool is found: the output is the same everywhere
        .output()
        .unwrap();
    (
        o.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
    )
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// Writes an executable script through a child `sh`, so its write descriptor never opens in the
/// test process. A fork from another test thread that lands while this process holds the script
/// open for writing keeps that descriptor until the child execs, and running the script then
/// fails with `Text file busy` (ETXTBSY, #494).
fn write_executable(path: &Path, body: &str) {
    use std::io::Write;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut child = Command::new("sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.as_bytes())
        .unwrap();
    assert!(
        child.wait().unwrap().success(),
        "cannot write {}",
        path.display()
    );
}

const PORTAL: &str = r#"
apiVersion: seikika.com/v1alpha1
portal: {name: demo, title: Demo, owner: group:maintainers, seikika: "0.1"}
connectors:
  - name: lint
    package: builtin:runner
    runtime: in-image
    config: {name: lint, jobs: [{name: ruff, command: [ruff, check, --output-format, sarif, "{files}"], parse: sarif, files: ["*.py"]}]}
    records: [ruff]
kinds:
  - name: File
    identityFrom: [connector:lint]
    fields: {title: {type: string}}
    sources: {default: [connector:lint]}
    map: [{from: lint/ruff, id: "'file:' + record.path", set: "{'title': record.path}"}]
tools:
  ruff: {version: 0.14.0, install: {pypi: ruff, mise: "pipx:ruff", aqua: astral-sh/ruff}}
  actionlint: {version: 1.7.12, install: {mise: "aqua:rhysd/actionlint", aqua: rhysd/actionlint}, versionArgs: [-version]}
"#;

fn repo(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("seikika-tools-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, ".seikika/seikika.yaml", PORTAL);
    root
}

#[test]
fn retired_tool_discovery_is_unavailable() {
    let (ok, help) = seikika(&["tools", "--help"]);
    assert!(ok, "{help}");
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("find "))
    );
    let (ok, output) = seikika(&["tools", "find", "--format", "json"]);
    assert!(!ok, "{output}");
    assert!(
        output.contains("unrecognized subcommand 'find'"),
        "{output}"
    );
}

#[test]
fn config_and_install_take_the_one_pin() {
    let root = repo("pin");
    let portal = root.join(".seikika");
    let p = portal.to_str().unwrap();
    let (ok, mise) = seikika(&["tools", "config", p, "--for", "mise"]);
    assert!(ok, "{mise}");
    assert!(
        mise.contains(r#""aqua:rhysd/actionlint" = "1.7.12""#),
        "{mise}"
    );
    assert!(mise.contains(r#""pipx:ruff" = "0.14.0""#), "{mise}");
    let (_, pypi) = seikika(&["tools", "config", p, "--for", "pypi"]);
    assert!(pypi.contains("ruff==0.14.0"), "{pypi}");
    assert!(
        pypi.contains("note: actionlint declares no pypi id"),
        "{pypi}"
    );
    let (_, aqua) = seikika(&["tools", "config", p, "--for", "aqua"]);
    assert!(aqua.contains("- name: rhysd/actionlint@v1.7.12"), "{aqua}");
    // Nothing is on the PATH: no installer is available, so every tool is skipped and it fails.
    let (ok, dry) = seikika(&["tools", "install", p, "--dry-run"]);
    assert!(!ok);
    assert!(
        dry.contains("SKIP    ruff 0.14.0: no installer available"),
        "{dry}"
    );
    let (_, via) = seikika(&["tools", "install", p, "--via", "pip", "--dry-run"]);
    assert!(
        via.contains("install ruff 0.14.0 via pip: python3 -m pip install ruff==0.14.0"),
        "{via}"
    );
    assert!(
        via.contains("SKIP    actionlint 1.7.12: declares no pip id"),
        "{via}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// `seikika report` says which declared tools are missing or off their pins before connectors run
/// them, so off-pin findings are not mistaken for regressions; fixture runs start no tool.
#[test]
fn report_warns_about_tools_off_their_pins() {
    let root = repo("report-pins");
    let bin = root.join("bin");
    write_executable(&bin.join("ruff"), "#!/bin/sh\necho ruff 0.16.9\n");
    let portal = root.join(".seikika");
    let run = |extra: &[&str]| {
        let mut args = vec!["report", portal.to_str().unwrap(), "--skip", "lint"];
        args.extend_from_slice(extra);
        let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(&args)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    let live = run(&[]);
    assert!(
        live.contains("WARN  WRONG   tool ruff: wants 0.14.0, found \"ruff 0.16.9\""),
        "{live}"
    );
    assert!(
        live.contains("WARN  MISSING tool actionlint 1.7.12"),
        "{live}"
    );
    let fixtures = run(&["--fixtures"]);
    assert!(!fixtures.contains("WARN  WRONG"), "{fixtures}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_requires_an_explicit_installer_format() {
    let root = repo("config-installer");
    let portal = root.join(".seikika");
    write(&root, "aqua.yaml", "packages: []\n");
    let (ok, out) = seikika(&["tools", "config", portal.to_str().unwrap()]);
    assert!(!ok);
    assert!(out.contains("--for <INSTALLER>"), "{out}");
    assert!(!out.contains("aqua.yaml"), "{out}");
    let (ok, out) = seikika(&["tools", "config", "--for", "aqua", portal.to_str().unwrap()]);
    assert!(ok, "{out}");
    std::fs::remove_dir_all(root).unwrap();
}
