//! The build script says when the embedded UI is older than its sources.

use std::fs;
use std::path::Path;

#[allow(dead_code)]
#[path = "../build.rs"]
mod build;

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_stale_build_names_a_changed_source_and_the_command() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let output = "crates/seikika-api/ui-dist/index.html";
    write(root, output, "built");
    // CI can restore the output without its record.
    assert_eq!(build::check(root), (vec![root.join(output)], vec![]));

    let (page, theme) = ("npm/ui/src/page.vue", "npm/ui-kit/src/theme.css");
    write(root, page, "page");
    write(root, theme, "theme");
    let record = format!(
        "{}  {page}\n{}  {theme}\n",
        build::sha256(b"page"),
        build::sha256(b"theme")
    );
    write(root, "npm/ui/.embedded-sources", &record);
    let (watched, warnings) = build::check(root);
    assert_eq!(warnings, Vec::<String>::new());
    assert!(watched.contains(&root.join(theme)));

    write(root, theme, "changed");
    let (_, warnings) = build::check(root);
    assert_eq!(
        warnings,
        [format!(
            "{output} is out of date: 1 of its source files changed since it was built, such as {theme}. Run `mise run build:ui`, then build again."
        )]
    );

    // Watching a deleted file would make Cargo rebuild the crate every time, and watching nothing
    // would keep the warning after the file is restored.
    fs::remove_file(root.join(theme)).unwrap();
    let (watched, warnings) = build::check(root);
    assert_eq!(warnings.len(), 1);
    assert!(!watched.contains(&root.join(theme)));
    assert!(watched.contains(&root.join("npm/ui-kit/src")));
    // The checkout holds Cargo's own output, so watching it would do the same.
    write(root, "npm/ui/.embedded-sources", "0  pnpm-lock.yaml\n");
    let (watched, warnings) = build::check(root);
    assert_eq!(warnings.len(), 1);
    assert!(!watched.contains(&root.to_path_buf()));
}
