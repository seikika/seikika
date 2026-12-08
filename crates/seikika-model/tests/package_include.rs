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
