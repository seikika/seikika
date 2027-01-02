//! Package pins against `package-pins.json`, whose digests come from a second implementation of
//! `docs/reference/package-identity.md`.

use seikika_model::package::{content_hash, pin};
use serde_json::{Value, json};
use std::path::Path;

fn package(files: &Value) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, content) in files.as_object().unwrap() {
        let file = dir.path().join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content.as_str().unwrap()).unwrap();
    }
    dir
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("package-pins.json")).unwrap()
}

#[test]
fn every_vector_has_its_published_pin() {
    let vectors = vectors();
    let mut seen = std::collections::HashSet::new();
    for v in vectors["accepted"].as_array().unwrap() {
        let (dir, name) = (package(&v["files"]), &v["name"]);
        assert_eq!(pin::pin(dir.path()).unwrap(), v["pin"], "{name}");
        assert_eq!(content_hash(dir.path()), v["old"], "{name}");
        let (new, old) = (v["pin"].as_str().unwrap(), v["old"].as_str().unwrap());
        assert_eq!(pin::check(dir.path(), new), Ok(pin::Format::Current));
        assert_eq!(pin::check(dir.path(), old), Ok(pin::Format::Old));
        seen.insert(new.to_owned());
    }
    // "Git's data" is the smallest package, which is the one pin two vectors share.
    assert_eq!(
        seen.len(),
        vectors["accepted"].as_array().unwrap().len() - 1
    );
}

#[cfg(unix)] // Windows cannot store two of these names.
#[test]
fn packages_without_one_name_everywhere_have_no_pin() {
    for v in vectors()["refused"].as_array().unwrap() {
        let dir = package(&v["files"]);
        assert!(pin::pin(dir.path()).is_err(), "{}", v["name"]);
    }
}

#[test]
fn packages_that_shared_an_old_pin_have_their_own() {
    let vectors = vectors();
    let [honest, merged, moved] = [1, 2, 3].map(|i| &vectors["accepted"][i]);
    for other in [merged, moved] {
        assert_eq!(honest["old"], other["old"]);
        let served = package(&other["files"]);
        let refused = pin::check(served.path(), honest["pin"].as_str().unwrap());
        assert!(refused.unwrap_err().contains("doesn't match seikika.lock"));
    }
}

#[cfg(unix)]
#[test]
fn links_and_missing_directories_have_no_pin_and_modes_do_not_count() {
    use std::os::unix::fs::PermissionsExt;
    let dir = package(&json!({"seikika-package.yaml": "name: x\n", "run.sh": "true\n"}));
    let before = pin::pin(dir.path()).unwrap();
    let script = dir.path().join("run.sh");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir(dir.path().join("empty")).unwrap();
    assert_eq!(pin::pin(dir.path()).unwrap(), before);
    for target in ["run.sh", "empty", "nowhere"] {
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(target, &link).unwrap();
        assert!(pin::pin(dir.path()).unwrap_err().contains("link: "));
        std::fs::remove_file(link).unwrap();
    }
    assert!(pin::pin(&dir.path().join("nowhere")).is_err());
}

#[test]
fn a_pin_or_lock_from_a_later_version_is_refused() {
    let digest = "a".repeat(64);
    for unknown in [
        format!("v3:sha256:{digest}"),
        format!("v2:sha512:{digest}"),
        "v2:sha256:".into(),
        String::new(),
    ] {
        let why = pin::check(Path::new("."), &unknown).unwrap_err();
        assert!(why.contains("does not know"), "{why}");
    }
    for lock in [
        r#"{"format": "seikika-lock/v2", "packages": {}}"#,
        r#"{"format": "seikika-lock/v1", "packages": []}"#,
        "[]",
        "<<<<<<< ours",
    ] {
        assert!(pin::parse_lock(lock).is_err(), "{lock}");
    }
    assert!(pin::parse_lock(r#"{"packages": {}}"#).is_ok());
}

#[test]
fn the_lock_schema_takes_both_pin_formats_and_nothing_else() {
    let digest = "a".repeat(64);
    let lock = |pin: &str| json!({"format": pin::LOCK_FORMAT, "packages": {"github:o/r@1": pin}});
    let valid = |pin: &str| seikika_model::schema::lock().is_valid(&lock(pin));
    assert!(valid(&format!("{}{digest}", pin::PREFIX)));
    assert!(valid(&digest));
    for bad in [&digest[1..], "v2:sha256:", &format!("v3:sha256:{digest}")] {
        assert!(!valid(bad), "{bad}");
    }
}
