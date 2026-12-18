//! Settings are trusted, but accidental misconfiguration must fail closed.
use super::*;
use serde_json::json;

#[test]
fn rejects_ambiguous_settings_and_unsafe_destinations() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("origin.json");
    let cache = dir.path().join("cache");
    fs::write(
        &file,
        r#"{"kind":"directory","path":"store","path":"other"}"#,
    )
    .unwrap();
    assert!(config(&file).is_err());
    for bad in [
        json!({"kind":"directory","path":"store","token":"secret"}),
        json!({"kind":"s3","prefix":"s3://bucket/../other"}),
        json!({"kind":"s3","prefix":"s3://bucket","endpoint":"http://127.0.0.1"}),
        json!({"kind":"github","repository":"..//org","artifactId":2}),
        json!({"kind":"github","repository":"team/name","artifactId":0}),
        json!({"kind":"command","argv":[]}),
        json!({"kind":"command","argv":["fetch"],"env":["=oops"]}),
        json!({"kind":"http","base":"http://127.0.0.1","tokenEnv":"TOKEN"}),
    ] {
        fs::write(&file, bad.to_string()).unwrap();
        assert!(Origin::open(&file, &cache).is_err(), "{bad}");
    }
    assert!(!cache.exists());
}

#[test]
fn rejects_indirect_or_credentialed_http() {
    for bad in [
        "file:///tmp",
        "http://localhost",
        "http://example.com",
        "http://127.0.0.1.example.org/",
        "https://user@example.com",
        "https://:secret@example.com",
        "https://example.com/#secret",
        "https://example.com?token",
    ] {
        assert!(http::base_url(bad).is_err(), "{bad}");
    }
    for base in [
        "https://example.org/export",
        "http://[::1]/export",
        "http://127.0.0.1/export/",
    ] {
        let url = http::base_url(base).unwrap().join("dataset.json").unwrap();
        assert_eq!(url.path(), "/export/dataset.json");
    }
}

#[test]
#[cfg(unix)]
fn bounds_adapter_output_before_publication() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("origin.json");
    let cache = dir.path().join("cache");
    let settings = json!({"kind":"command","argv":["printf","%s"]});
    fs::write(&file, settings.to_string()).unwrap();
    let mut origin = Origin::open(&file, &cache).unwrap();
    let target = cache.join("target");
    let err = origin
        .ensure(&target, "abcd", &hex(b"abcd"), 3)
        .unwrap_err();
    assert!(err.contains("budget"));
    assert!(!target.exists());
}
