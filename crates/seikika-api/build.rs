//! Warn when the UI embedded from `ui-dist` or the CLI's `report-dist` is older than its sources.
//! Neither directory is in Git, so a merge or a checkout can change the sources and leave the build
//! behind. The published crate leaves this script out: it has no sources to compare.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // Read at run time: checkouts that share a target directory share the compiled script.
    let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets it");
    let (watched, warnings) = check(&Path::new(&crate_dir).join("../.."));
    for path in watched {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    for warning in warnings {
        println!("cargo::warning={warning}");
    }
}

/// The files that decide the answer in the checkout at `root`, and a warning for each stale build.
pub fn check(root: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let mut watched = Vec::new();
    let mut warnings = Vec::new();
    // The UI package, whose build records its sources (scripts/embedded-sources.mjs), and the output.
    for (package, output) in [
        ("npm/ui", "crates/seikika-api/ui-dist/index.html"),
        (
            "npm/report-ui",
            "crates/seikika-cli/report-dist/report.html",
        ),
    ] {
        let file = root.join(package).join(".embedded-sources");
        watched.extend(
            [root.join(output), file.clone()]
                .into_iter()
                .filter(|path| path.exists()),
        );
        // No record: a build older than this check, or one restored from a CI artifact.
        let Ok(record) = std::fs::read(file) else {
            continue;
        };
        let record = String::from_utf8_lossy(&record);
        let mut read = |file: &str| {
            let path = root.join(file);
            let bytes = std::fs::read(&path).ok();
            // Cargo reruns this script on every build if it watches a missing file. Its folder
            // changes when the file comes back. The checkout itself holds `target`, which always
            // changes.
            let mut inside = path.ancestors().take_while(|p| *p != root);
            watched.extend(inside.find(|p| p.exists()).map(Path::to_path_buf));
            bytes
        };
        let changed: Vec<&str> = record
            .lines()
            .filter_map(|line| line.split_once("  "))
            .filter(|(digest, file)| read(file).is_none_or(|bytes| sha256(&bytes) != *digest))
            .map(|(_, file)| file)
            .collect();
        if let Some(first) = changed.first() {
            warnings.push(format!(
                "{output} is out of date: {} of its source files changed since it was built, such as {first}. Run `mise run build:ui`, then build again.",
                changed.len()
            ));
        }
    }
    (watched, warnings)
}

pub fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
