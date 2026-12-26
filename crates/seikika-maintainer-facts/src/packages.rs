//! Standard package manifests and their public guides.

use crate::site;
use serde_json::{Value, json};
use std::path::Path;

fn record(root: &Path, site_dir: &site::Site, rel: &str) -> Value {
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let manifest: Value = serde_norway::from_str(&text).unwrap_or(Value::Null);
    let slug = Path::new(rel)
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    json!({
        "path": rel,
        "name": manifest["name"].as_str().unwrap_or_default(),
        "version": manifest["version"].as_str().unwrap_or_default(),
        "publicGuide": site::public_guide(root, site_dir, "packages", slug),
        "guideGaps": site::guide_gaps(root, site_dir, slug),
    })
}

pub(super) fn measure(input: &crate::Input) -> Result<(), String> {
    let root = &input.root;
    let dir = input.options["siteDir"].as_str().unwrap_or("site");
    let site = site::Site::new(root, dir);
    for rel in input.selected("standardPackages")? {
        crate::emit("standard-package", rel, &record(root, &site, rel));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_standard_package_reports_its_name_and_version() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("packages/files")).unwrap();
        std::fs::write(
            dir.path().join("packages/files/seikika-package.yaml"),
            "name: files\nversion: 0.2.0\n",
        )
        .unwrap();
        let rec = record(
            dir.path(),
            &site::Site::new(dir.path(), "site"),
            "packages/files/seikika-package.yaml",
        );
        assert_eq!(rec["name"], "files");
        assert_eq!(rec["version"], "0.2.0");
        assert!(rec["publicGuide"].is_null());
    }
}
