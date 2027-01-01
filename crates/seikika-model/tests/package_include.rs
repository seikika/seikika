//! Including a package records its directory, so readers can find the evidence it ships, such as
//! its own test portal (D01M99N8QYMHMHDV1N7H97AV9EZ).

use std::path::Path;

#[test]
fn an_included_package_is_recorded_with_its_fragments() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/meta-scoring/tests");
    let src = seikika_model::load::load(&tests).expect("the package's test portal loads");
    let package = tests.join("..").canonicalize().unwrap();
    let recorded: Vec<_> = src
        .packages
        .iter()
        .map(|p| p.canonicalize().unwrap())
        .collect();
    assert_eq!(recorded, [package]);
    // Its fragments were merged: the package's scorecards are in the document.
    let cards = src.document["scorecards"].as_array().expect("scorecards");
    assert!(cards.iter().any(|c| c["name"] == "meta-rule"));
}

#[test]
fn a_portal_without_packages_records_none() {
    let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/repo-portal-starter");
    let src = seikika_model::load::load(&starter).expect("the starter loads");
    assert!(src.packages.is_empty());
}

/// Validate a portal that includes a package whose `seikika-package.yaml` ends with `more`.
fn with_metadata(more: &str) -> Result<seikika_model::diagnostics::Report, String> {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    std::fs::create_dir_all(dir.path().join("pkg/fragments")).unwrap();
    write("pkg/fragments/a.yaml", "{}");
    write(
        "pkg/seikika-package.yaml",
        &format!("apiVersion: seikika.com/package/v0\nname: demo\nversion: 1.0.0\n{more}"),
    );
    write(
        "seikika.yaml",
        "apiVersion: seikika.com/v1alpha1\nportal: {name: demo, title: Demo, owner: group:maintainers, seikika: \"0.1\"}\ninclude:\n  - package: ./pkg\n",
    );
    seikika_model::validate::validate_portal(dir.path()).map_err(|e| e.to_string())
}

#[test]
fn a_package_for_other_releases_is_refused() {
    let why = with_metadata("seikika: '>=9000.1'\n").unwrap_err();
    for part in ["./pkg", ">=9000.1.0", env!("CARGO_PKG_VERSION")] {
        assert!(why.contains(part), "{part} is not in: {why}");
    }
    let old = with_metadata("seikika: '>=0.1 <0.2'\n").unwrap_err();
    assert!(old.contains(">=0.1.0 <0.2.0"), "{old}");
    // What this release cannot read is explained by the range, not by the part it cannot read.
    let later = with_metadata("seikika: '9000.1'\nparameters: {a: {type: unheard-of}}\n");
    assert!(later.unwrap_err().contains("9000.1.0"));
    for works in ["", "seikika: '0.2'\n", "seikika: '>=0.2 <9000.0'\n"] {
        let report = with_metadata(works).unwrap();
        assert!(report.ok() && report.warnings.is_empty(), "{report:?}");
    }
}

#[test]
fn what_a_package_says_without_effect_is_a_warning() {
    let report = with_metadata(
        "exports: {kinds: [A]}\nseikika: 0.20\nparameters: {limit: {default: 1, type: integer, tightens: lower}}\ntools: {}\n",
    )
    .unwrap();
    assert!(report.ok(), "{report:?}");
    let mut paths: Vec<_> = report.warnings.iter().map(|w| w.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        ["/exports", "/parameters/limit/tightens", "/seikika"]
    );
    for warning in &report.warnings {
        assert_eq!(warning.code, "setting.no-effect");
        assert_eq!(warning.file, "demo:seikika-package.yaml");
    }
    let range = with_metadata("seikika: ^0.22\n").unwrap().warnings;
    assert!(range[0].message.contains(">=0.22 <1.0"), "{range:?}");
}

#[test]
fn a_package_that_is_not_installed_or_of_another_format_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let fragments = || seikika_model::package::fragments(dir.path(), &Default::default(), "");
    assert!(fragments().unwrap_err().contains("run `seikika install`"));
    let file = dir.path().join("seikika-package.yaml");
    std::fs::write(file, "apiVersion: seikika.com/package/v1\n").unwrap();
    assert!(fragments().unwrap_err().contains("seikika.com/package/v0"));
}
