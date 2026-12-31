use super::*;

#[test]
fn rejects_ambiguous_objects_numbers_and_trailing_data() {
    for text in [
        r#"{"x":[{"a":1,"\u0061":2}]}"#,
        r#""\ud800""#,
        "18446744073709551616",
        "-9223372036854775809",
        "1e400",
        "[1] null",
    ] {
        assert!(strict(text.as_bytes()).is_err(), "{text}");
    }
    assert!(strict(&[b'"', 255, b'"']).is_err());
}

#[test]
fn preserves_the_integer_domain_and_literal_data() {
    let text = r#"{"$serde_json::private::RawValue":["18446744073709551616","\\\"","\\",18446744073709551615,-9223372036854775808,1.25e-5,2e21]}"#;
    let root = strict(text.as_bytes()).unwrap();
    let rows = &root["$serde_json::private::RawValue"];
    assert_eq!(rows[0], "18446744073709551616");
    assert_eq!(rows[3], u64::MAX);
    assert_eq!(rows[4], i64::MIN);
    assert_eq!(rows[5], 1.25e-5);
    assert_eq!(rows[6], 2e21);
}

#[test]
fn caps_container_depth_including_empty_arrays() {
    let nested = |n| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(strict(nested(64).as_bytes()).is_ok());
    assert!(strict(nested(65).as_bytes()).is_err());
}

#[test]
fn reads_exact_published_bytes_and_checks_every_digest() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("export");
    let mut writer = Writer::new(&dir).unwrap();
    let contents = b"{} \r\n";
    let digest = writer.part(contents, "ndjson").unwrap();
    assert_eq!(writer.part(contents, "ndjson").unwrap(), digest);
    assert!(!dir.exists());
    let root = writer.finish(b"{ }").unwrap();
    let mut files = Files::new(&dir).unwrap();
    assert!(files.root(&digest).is_err());
    assert_eq!(files.root(&root).unwrap(), b"{ }");
    assert_eq!(files.part(&digest, "ndjson").unwrap(), contents);
    fs::write(dir.join(format!("{digest}.ndjson")), b"{}\n").unwrap();
    assert!(files.part(&digest, "ndjson").is_err());
    assert!(files.part("../dataset", "json").is_err());
    assert!(files.part(&digest, "json/../dataset").is_err());
    assert!(Writer::new(&dir).is_err());
}

#[test]
fn never_overwrites_a_competing_export() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("same");
    let a = Writer::new(&dir).unwrap();
    let b = Writer::new(&dir).unwrap();
    a.finish(b"first").unwrap();
    assert!(b.finish(b"second").is_err());
    assert_eq!(fs::read(dir.join("dataset.json")).unwrap(), b"first");
}

#[test]
fn accounts_for_repeated_references_and_empty_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("export");
    let mut writer = Writer::new(&dir).unwrap();
    let digest = writer.part(b"", "ndjson").unwrap();
    let root = writer.finish(b"{}").unwrap();
    let mut files = Files::new(&dir).unwrap();
    files.root(&root).unwrap();
    files.budget.files = 1;
    assert!(files.part(&digest, "ndjson").is_ok());
    assert!(files.part(&digest, "ndjson").is_err());
    let mut files = Files::new(&dir).unwrap();
    files.budget.bytes = 3;
    assert!(files.root(&root).is_ok());
    assert!(files.root(&root).is_err());
}

#[cfg(unix)]
#[test]
fn refuses_aliases_even_when_the_digest_matches() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("export");
    let alias = tmp.path().join("alias");
    let root = Writer::new(&dir).unwrap().finish(b"{}").unwrap();
    symlink(&dir, &alias).unwrap();
    assert!(Files::new(&alias).is_err());
    let target = dir.join("dataset.json");
    symlink(&target, dir.join(format!("{root}.json"))).unwrap();
    let mut files = Files::new(&dir).unwrap();
    assert!(files.part(&root, "json").is_err());
    fs::hard_link(&target, tmp.path().join("hard")).unwrap();
    assert!(files.root(&root).is_err());
}

#[test]
fn limits_manifest_and_total_bytes_on_both_sides() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("oversized");
    let writer = Writer::new(&dir).unwrap();
    assert!(writer.finish(&vec![0; ROOT_LIMIT as usize + 1]).is_err());
    assert!(!dir.exists());

    let mut writer = Writer::new(&dir).unwrap();
    writer.budget.bytes = 2;
    writer.part(b"{}", "json").unwrap();
    assert!(writer.part(b"{}", "json").is_err());
    assert!(writer.finish(b"{}").is_err());
    assert!(!dir.exists());

    fs::create_dir(&dir).unwrap();
    fs::File::create(dir.join(ROOT))
        .unwrap()
        .set_len(ROOT_LIMIT + 1)
        .unwrap();
    let mut files = Files::new(&dir).unwrap();
    assert!(files.root(&hex(b"{}")).is_err());
    assert_eq!(files.budget.bytes, LIMIT);
}

/// What a producer may publish under version 1. A limit can grow, and a lower one would refuse
/// datasets that were valid when somebody published them.
#[test]
fn version_1_keeps_its_limits() {
    const MIB: u64 = 1024 * 1024;
    const { assert!(super::ROOT_LIMIT >= 4 * MIB) };
    let mut budget = Budget::new();
    budget.charge(128 * MIB).unwrap();
    let mut budget = Budget::new();
    for _ in 0..4096 {
        budget.charge(32 * 1024).unwrap();
    }
}
