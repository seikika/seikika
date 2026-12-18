//! A serialized manifest carries the CI configuration, but cannot grant local review access.
use seikika_model::{Manifest, ci::Hosts};
use serde_json::json;

#[test]
fn ci_targets_survive_exchange_without_transferring_local_review_authority() {
    let mut portal: Manifest = serde_json::from_value(json!({
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "example", "owner": "group:platform", "seikika": "0.14"},
        "ci": [{"name": "build", "type": "gitlab-ci", "projects": ["team/*"]}]
    }))
    .unwrap();
    let key = ("scorecard".to_owned(), "service".to_owned());
    portal
        .review_sources
        .insert(key.clone(), "/private/root".into());
    portal
        .review_files
        .insert(key, "/private/root/review.yaml".into());

    // A truncated write must fail before the receiver treats it as a complete manifest.
    let mut short = [0_u8; 8];
    let error = serde_json::to_writer(short.as_mut_slice(), &portal).unwrap_err();
    assert!(error.is_io());

    let packet = serde_json::to_string(&portal).unwrap();
    assert!(!packet.contains("/private/root"));
    let received: Manifest = serde_json::from_str(&packet).unwrap();
    assert!(received.review_sources.is_empty());
    assert!(received.review_files.is_empty());
    let hosts = Hosts::of(&received);
    assert_eq!(hosts.host("build"), Some(&portal.ci[0]));
    assert!(hosts.host("unknown").is_none());
}
