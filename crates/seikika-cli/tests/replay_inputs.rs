//! Operator-owned input bundles are private, immutable and selected explicitly.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn report(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(dir)
        .args([
            "report",
            ".",
            "-o",
            "json",
            "--skip",
            "seikika,seikika-assessments",
        ])
        .args(args)
        .output()
        .unwrap()
}

fn capture(root: &Path) -> String {
    fs::write(root.join("seikika.yaml"), "apiVersion: seikika.com/v1alpha1\nportal: {name: demo, owner: 'group:owners', seikika: '0.1'}\n").unwrap();
    let output = report(
        root,
        &["--capture-inputs", "inputs", "--input-state", "tree:first"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = fs::read(root.join("inputs")).unwrap();
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

fn replay(root: &Path, pin: &str, more: &[&str]) -> Output {
    let mut args = vec![
        "--replay-inputs",
        "inputs",
        "--inputs-sha256",
        pin,
        "--input-state",
        "tree:first",
        "--max-input-age",
        "600",
    ];
    args.extend_from_slice(more);
    report(root, &args)
}

#[test]
fn empty_selection_is_explicit_and_has_no_git_revision() {
    let dir = tempfile::tempdir().unwrap();
    let pin = capture(dir.path());
    let output = replay(dir.path(), &pin, &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(doc["sourceRevision"], Value::Null);
    assert_eq!(doc["inputBundleSha256"], pin);
    for option in [
        "--fixtures",
        "--cache",
        "--update",
        "--capture-inputs=second",
        "--observations=other",
    ] {
        assert_eq!(replay(dir.path(), &pin, &[option]).status.code(), Some(2));
    }
    assert!(!dir.path().join("second").exists());
}

#[test]
fn private_file_is_never_overwritten_and_noncanonical_bytes_fail() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let pin = capture(root);
    let again = report(
        root,
        &["--capture-inputs", "inputs", "--input-state", "tree:second"],
    );
    assert_eq!(again.status.code(), Some(2));
    let path = root.join("inputs");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    }
    let original = fs::read(&path).unwrap();
    assert_eq!(
        Sha256::digest(&original)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        pin
    );
    let mut altered: Value = serde_json::from_slice(&original).unwrap();
    altered["unknownRequirement"] = json!(true);
    let bytes = serde_json::to_vec(&altered).unwrap();
    fs::write(&path, &bytes).unwrap();
    let repinned = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(replay(root, &repinned, &[]).status.code(), Some(2));
}
