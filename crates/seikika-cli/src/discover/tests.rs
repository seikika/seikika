use super::*;
use tempfile::tempdir;

#[test]
fn configs_and_comments_are_not_invocations() {
    let dir = tempdir().unwrap();
    let lib: Library = serde_json::from_str(LIBRARY).unwrap();
    fs::write(dir.path().join("tsconfig.json"), "{}").unwrap();
    fs::write(
        dir.path().join("package.json"),
        r#"{"scripts":{"lint":"eslint .","config":"tsc --showConfig"},"dependencies":{"tsc":"1"}}"#,
    )
    .unwrap();
    fs::write(dir.path().join("Makefile"), "# cargo clippy\n").unwrap();
    let inv = scan::inventory(dir.path(), &lib, &Annotations::default(), Mode::Root).unwrap();
    assert_eq!(inv.standards["lint"].sites, ["package.json:1"]);
    assert!(inv.standards["types"].sites.is_empty());
    assert!(inv.standards["clippy"].sites.is_empty());
}
#[test]
fn nested_and_annotated_are_distinct() {
    let d = tempdir().unwrap();
    let lib: Library = serde_json::from_str(LIBRARY).unwrap();
    fs::create_dir(d.path().join("pkg")).unwrap();
    fs::write(
        d.path().join("pkg/Makefile"),
        "test:\n\tcargo clippy --all-targets",
    )
    .unwrap();
    fs::write(d.path().join("ci.sh"), "tsc --noEmit").unwrap();
    let mut a = Annotations::default();
    let get = |mode, config: &Annotations| scan::inventory(d.path(), &lib, config, mode).unwrap();
    assert!(get(Mode::Root, &a).standards["clippy"].sites.is_empty());
    assert_eq!(
        get(Mode::Library, &a).standards["clippy"].sites,
        ["pkg/Makefile:2"]
    );
    assert!(get(Mode::Library, &a).standards["types"].sites.is_empty());
    a.tasks.push("ci.sh".into());
    assert_eq!(
        get(Mode::Annotated, &a).standards["types"].sites,
        ["ci.sh:1"]
    );
    a.tasks.push("../missing".into());
    assert!(scan::inventory(d.path(), &lib, &a, Mode::Annotated).is_err());
}

#[test]
fn ignore_fixtures_and_workflow_titles() {
    let d = tempdir().unwrap();
    let lib: Library = serde_json::from_str(LIBRARY).unwrap();
    for folder in ["testdata", ".github/workflows"] {
        fs::create_dir_all(d.path().join(folder)).unwrap();
    }
    fs::write(d.path().join("testdata/Makefile"), "cargo clippy").unwrap();
    fs::write(d.path().join(".github/workflows/check.yml"),"name: cargo clippy\njobs:\n  ci:\n    steps:\n      - run: |\n          pnpm exec biome check .").unwrap();
    let inv = scan::inventory(d.path(), &lib, &Annotations::default(), Mode::Library).unwrap();
    assert_eq!(
        inv.standards["lint"].sites,
        [".github/workflows/check.yml:6"]
    );
    assert!(inv.standards["clippy"].sites.is_empty());
}
