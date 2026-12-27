//! `seikika template import`: the portal's settings for Backstage templates.

use std::path::Path;
use std::process::{Command, Output};

fn seikika(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .output()
        .expect("run seikika")
}

/// A checkout with one template, whose steps are `steps`.
fn checkout(steps: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a directory");
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .arg("-C")
            .arg(root.path())
            .args(args)
            .status();
        assert!(done.expect("run git").success());
    };
    git(&["init", "-q"]);
    git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:acme/templates.git",
    ]);
    std::fs::create_dir(root.path().join("job")).expect("a directory");
    let text = format!(
        "apiVersion: scaffolder.backstage.io/v1beta3\nkind: Template\nmetadata: {{name: Cron job}}\n\
         spec:\n  parameters:\n    required: [name]\n    properties: {{name: {{type: string}}}}\n  steps:\n{steps}"
    );
    std::fs::write(root.path().join("job/template.yaml"), text).expect("write the template");
    root
}

fn import(root: &Path, more: &[&str]) -> (Option<i32>, String, String) {
    let root = root.to_str().expect("a plain path");
    let out = seikika(&[&["template", "import", root], more].concat());
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn an_import_is_a_valid_portal() {
    let root = checkout("  - {id: log, action: 'debug:log', input: {message: hello}}\n");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report, "cron-job (job/template.yaml): runs unchanged\n");
    let portal = root.path().join("seikika.yaml");
    std::fs::write(&portal, manifest).expect("write the manifest");
    let checked = seikika(&["validate", root.path().to_str().expect("a plain path")]);
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stdout)
    );
}

#[test]
fn a_step_without_a_replacement_fails_the_import_and_is_named() {
    let root = checkout("  - {id: deploy, action: 'argocd:create-resources', input: {}}\n");
    let (code, manifest, report) = import(root.path(), &[]);
    assert_eq!(code, Some(1));
    assert!(
        report.contains("unsupported: deploy: uses argocd:create-resources"),
        "{report}"
    );
    assert!(manifest.contains("argocd:create-resources:"), "{manifest}");
}

#[test]
fn an_import_into_a_portal_prints_only_what_it_lacks() {
    let root = checkout("  - {id: log, action: 'debug:log', input: {message: hello}}\n");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/create-service");
    let example = example.to_str().expect("a plain path");
    let (code, manifest, report) = import(root.path(), &["--portal", example]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        !manifest.contains("apiVersion") && !manifest.contains("kinds:"),
        "{manifest}"
    );
    assert!(manifest.contains("kind: ServiceTemplate"), "{manifest}");
}

#[test]
fn a_directory_without_templates_is_an_error() {
    let root = tempfile::tempdir().expect("a directory");
    let (code, _, report) = import(root.path(), &[]);
    assert_ne!(code, Some(0));
    assert!(report.contains("holds no Backstage template"), "{report}");
}
