use super::*;
use std::fs;

/// A small checkout: two crates, a Python script, a README with an embedded Rust block, and
/// files that the excludes must skip.
fn checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    let files = [
        (
            "crates/alpha/src/lib.rs",
            "// Alpha.\nfn one() {}\n\nfn two() {}\nfn three() {}\n",
        ),
        ("crates/alpha/fixtures/skip.rs", "fn skipped() {}\n"),
        ("crates/beta/main.py", "# Beta.\nprint('b')\n"),
        ("crates/beta/src/lib.rs", "fn beta() {}\n"),
        (
            "README.md",
            "# Title\n\nProse.\n\n```rust\nfn shown() {}\n```\n",
        ),
        ("target/debug/build.rs", "fn generated() {}\n"),
    ];
    for (path, text) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }
    dir
}

fn counter(root: &Path, extra: Value) -> Result<Counter, String> {
    let mut config = json!({
        "root": root,
        "exclude": ["target", "crates/alpha/fixtures"],
        "units": [
            {"group": "crate", "globs": ["crates/*"]},
            {"group": "repo", "globs": ["."]}
        ]
    });
    for (key, value) in extra.as_object().into_iter().flatten() {
        config[key] = value.clone();
    }
    Counter::new(serde_json::from_value(config).map_err(|e| e.to_string())?)
}

#[test]
fn counts_each_language_and_skips_excluded_paths() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({})).unwrap().count().unwrap();
    let rust = snapshot.record(LANGUAGE, "language:rust").expect("rust");
    // alpha/src/lib.rs and beta/src/lib.rs; target/ and the anchored fixtures are excluded.
    assert_eq!(rust["files"], 2);
    assert_eq!(rust["code"], 4);
    assert_eq!(rust["comments"], 1);
    assert_eq!(rust["blanks"], 1);
    assert_eq!(rust["lines"], 6);
    assert_eq!(rust["name"], "Rust");
    // The reserved Language's id slug, from Linguist's name for it (D01M9CRSW2S96VQCG91H9CDSGZN).
    assert_eq!(rust["slug"], "rust");
    assert_eq!(rust["linguist"], "Rust");
    assert_eq!(rust["literate"], false);
    // The README's fenced block is Rust embedded in Markdown.
    assert_eq!(rust["embedded"]["files"], 1);
    assert_eq!(rust["embedded"]["code"], 1);
    let markdown = snapshot
        .record(LANGUAGE, "language:markdown")
        .expect("markdown");
    assert_eq!(markdown["literate"], true);
    assert_eq!(
        snapshot.external_ids(LANGUAGE),
        ["language:markdown", "language:python", "language:rust"]
    );
}

#[test]
fn code_share_is_a_percentage_of_all_counted_code() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({})).unwrap().count().unwrap();
    let total: f64 = snapshot
        .external_ids(LANGUAGE)
        .iter()
        .map(|id| {
            snapshot.record(LANGUAGE, id).unwrap()["codeShare"]
                .as_f64()
                .unwrap()
        })
        .sum();
    assert!((total - 100.0).abs() < 0.2, "shares sum to {total}");
    assert_eq!(share(1, 3), 33.3);
    assert_eq!(share(0, 0), 0.0);
}

#[test]
fn breaks_counts_down_by_unit() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({})).unwrap().count().unwrap();
    assert_eq!(
        snapshot.external_ids(UNIT),
        [
            "code-unit:crate/crates/alpha",
            "code-unit:crate/crates/beta",
            "code-unit:repo/."
        ]
    );
    let beta = snapshot
        .record(UNIT, "code-unit:crate/crates/beta")
        .expect("beta");
    assert_eq!(beta["name"], "beta");
    assert_eq!(beta["files"], 2);
    assert_eq!(beta["code"], 2);
    // Ties on code fall back to the language id, so the order is stable.
    assert_eq!(beta["primary"], "python");
    assert_eq!(beta["languages"][0]["id"], "python");
    assert_eq!(beta["languages"][1]["codeShare"], 50.0);
    let repo = snapshot
        .record(UNIT, "code-unit:repo/.")
        .expect("root unit");
    assert_eq!(repo["files"], 4);
    assert_eq!(repo["primary"], "rust");
    assert_eq!(
        repo["name"],
        dir.path().file_name().unwrap().to_string_lossy().as_ref()
    );
    let rust = snapshot.record(LANGUAGE, "language:rust").unwrap();
    let paths: Vec<_> = rust["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["path"].clone())
        .collect();
    assert_eq!(
        paths,
        [json!("crates/alpha"), json!("crates/beta"), json!(".")]
    );
}

#[test]
fn types_limit_the_languages_counted() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({"types": ["Python"]}))
        .unwrap()
        .count()
        .unwrap();
    assert_eq!(snapshot.external_ids(LANGUAGE), ["language:python"]);
    assert!(snapshot.record(LANGUAGE, "language:rust").is_none());
}

#[test]
fn unknown_ids_are_not_found() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({})).unwrap().count().unwrap();
    assert!(snapshot.record(LANGUAGE, "language:cobol").is_none());
    assert!(
        snapshot
            .record(UNIT, "code-unit:crate/crates/gamma")
            .is_none()
    );
    assert!(snapshot.record(UNIT, "code-unit:no-slash").is_none());
    assert!(
        snapshot
            .record(LANGUAGE, "code-unit:crate/crates/beta")
            .is_none()
    );
}

#[test]
fn rejects_invalid_configuration() {
    let dir = checkout();
    let bad = |extra: Value| counter(dir.path(), extra).err().unwrap_or_default();
    assert!(bad(json!({"units": [{"group": "Crate", "globs": ["crates/*"]}]})).contains("slug"));
    assert!(bad(json!({"units": [{"group": "crate", "globs": ["/abs/*"]}]})).contains("relative"));
    assert!(bad(json!({"units": [{"group": "crate", "globs": ["../up"]}]})).contains("relative"));
    assert!(bad(json!({"types": ["Klingon"]})).contains("unknown tokei language"));
    assert!(bad(json!({"colour": true})).contains("unknown field"));
    let missing = counter(&dir.path().join("missing"), json!({})).unwrap();
    assert!(missing.count().err().unwrap().contains("not a directory"));
}

#[test]
fn offers_units_and_files_only_when_configured() {
    let dir = checkout();
    let without = counter(dir.path(), json!({"units": []})).unwrap();
    assert_eq!(without.capabilities()["resync"], json!([LANGUAGE]));
    assert_eq!(
        counter(dir.path(), json!({})).unwrap().capabilities()["resync"],
        json!([LANGUAGE, UNIT])
    );
    let files = counter(dir.path(), json!({"units": [], "files": true})).unwrap();
    assert_eq!(files.capabilities()["resync"], json!([LANGUAGE, FILE]));
    assert_eq!(
        files.capabilities()["refresh"][FILE],
        json!(["external_ids"])
    );
    // Without `files` the portal never asks for a record per file.
    assert!(without.capabilities()["refresh"].get(FILE).is_none());
    let snapshot = without.count().unwrap();
    assert!(snapshot.external_ids(UNIT).is_empty());
    assert_eq!(
        snapshot.record(LANGUAGE, "language:rust").unwrap()["units"],
        json!([])
    );
}

#[test]
fn lists_each_counted_file_with_its_language() {
    let dir = checkout();
    let snapshot = counter(dir.path(), json!({})).unwrap().count().unwrap();
    // The excluded fixture and target/ files are not listed; paths use `/` from the root.
    assert_eq!(
        snapshot.external_ids(FILE),
        [
            "source-file:README.md",
            "source-file:crates/alpha/src/lib.rs",
            "source-file:crates/beta/main.py",
            "source-file:crates/beta/src/lib.rs",
        ]
    );
    let alpha = snapshot
        .record(FILE, "source-file:crates/alpha/src/lib.rs")
        .expect("alpha");
    assert_eq!(
        alpha,
        json!({"path": "crates/alpha/src/lib.rs", "language": "rust", "name": "Rust",
               "slug": "rust", "code": 3, "comments": 1, "blanks": 1, "lines": 5})
    );
    // A Markdown file is Markdown, even with a Rust block embedded in it.
    let readme = snapshot.record(FILE, "source-file:README.md").unwrap();
    assert_eq!(readme["language"], "markdown");
    assert_eq!(readme["slug"], "markdown");
    assert!(
        snapshot
            .record(FILE, "source-file:crates/alpha/fixtures/skip.rs")
            .is_none()
    );
}

#[test]
fn tokei_names_map_to_linguist_names() {
    // Every table entry names a language Linguist knows, or the counts would reach no entity.
    for (tokei, linguist) in crate::LINGUIST_NAMES {
        assert_eq!(crate::linguist_name(tokei), Some(linguist), "{tokei}");
    }
    assert_eq!(crate::linguist_name("Rust"), Some("Rust"));
    // Letter case differs: tokei's AWK is Linguist's Awk.
    assert_eq!(crate::linguist_name("AWK"), Some("Awk"));
    assert_eq!(crate::linguist_name("Shell"), Some("Shell"));
    assert_eq!(crate::linguist_name("Hex0"), None);
    assert_eq!(crate::slug("C++"), "cpp");
}

#[test]
fn languages_that_share_a_linguist_language_are_summed() {
    // tokei counts .c as C and .h as C Header; Linguist calls both C, so the portal's
    // language:c gets both, from whichever record it reads.
    let dir = tempfile::tempdir().expect("temp dir");
    fs::create_dir_all(dir.path().join("lib")).unwrap();
    fs::write(
        dir.path().join("lib/a.c"),
        "int a(void) { return 1; }\nint b;\n",
    )
    .unwrap();
    fs::write(dir.path().join("lib/a.h"), "int a(void);\n").unwrap();
    let config = json!({"root": dir.path(), "units": [{"group": "lib", "globs": ["lib"]}]});
    let snapshot = Counter::new(serde_json::from_value(config).unwrap())
        .unwrap()
        .count()
        .unwrap();
    let c = snapshot.record(LANGUAGE, "language:c").expect("c");
    let header = snapshot
        .record(LANGUAGE, "language:cheader")
        .expect("header");
    assert_eq!(
        (c["code"].clone(), header["code"].clone()),
        (json!(2), json!(1))
    );
    assert_eq!(c["slug"], "c");
    assert_eq!(header["slug"], "c");
    assert_eq!(c["linguistTotals"], header["linguistTotals"]);
    let totals = &c["linguistTotals"];
    assert_eq!(totals["files"], 2);
    assert_eq!(totals["code"], 3);
    assert_eq!(totals["codeShare"], 100.0);
    assert_eq!(totals["unitCount"], 1);
    assert_eq!(totals["units"][0]["code"], 3);
    assert_eq!(totals["units"][0]["path"], "lib");
    assert_eq!(totals["name"], "C, C Header");
    let unit = snapshot.record(UNIT, "code-unit:lib/lib").expect("unit");
    assert_eq!(unit["languages"].as_array().unwrap().len(), 2);
    assert_eq!(
        unit["linguistLanguages"],
        json!([{"slug": "c", "files": 2, "code": 3,
        "comments": 0, "blanks": 0, "lines": 3, "codeShare": 100.0}])
    );
}
