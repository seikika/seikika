//! Read and version the workspace connector’s declared documentation review inputs.
use sha2::{Digest, Sha256};
use std::path::{Component, Path};
fn digest_prefix(bytes: &[u8]) -> String {
    bytes.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// Owner-declared guide, subjects and evidence paths for writing assessments.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageReview {
    guide: String,
    pages: std::collections::BTreeMap<String, Vec<String>>,
}

fn relative_file(name: &str) -> bool {
    !name.is_empty()
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn review_path(root: &Path, name: &str) -> Option<std::path::PathBuf> {
    if !relative_file(name) {
        return None;
    }
    let path = root.join(name).canonicalize().ok()?;
    (path.starts_with(root.canonicalize().ok()?) && path.is_file()).then_some(path)
}

impl PageReview {
    /// Read a checkout-relative scope and reject invalid paths before collection.
    pub fn load(root: &Path, file: &str) -> Result<Self, String> {
        let read = |name: &str| -> Result<Vec<u8>, String> {
            let path = review_path(root, name)
                .ok_or_else(|| format!("pageReview {name}: expected a checkout file"))?;
            std::fs::read(path).map_err(|e| format!("pageReview {name}: {e}"))
        };
        let cfg: Self =
            serde_json::from_slice(&read(file)?).map_err(|e| format!("pageReview {file}: {e}"))?;
        if cfg.pages.is_empty() {
            return Err(format!("pageReview {file}: expected at least one page"));
        }
        for path in cfg
            .pages
            .keys()
            .chain(std::iter::once(&cfg.guide))
            .chain(cfg.pages.values().flatten())
        {
            if !relative_file(path) {
                return Err(format!(
                    "pageReview {file}: {path:?} must be checkout-relative"
                ));
            }
        }
        Ok(cfg)
    }

    /// Inputs the published page would need, even before the subject file exists.
    pub fn inputs(&self, rel: &str) -> Option<Vec<String>> {
        let files = self.pages.get(rel)?;
        let mut paths = vec![rel.to_owned(), self.guide.clone()];
        paths.extend(files.iter().cloned());
        paths.sort();
        paths.dedup();
        Some(paths)
    }

    /// Hash available inputs for a collected subject and report missing dependencies.
    pub fn version(
        &self,
        root: &Path,
        rel: &str,
    ) -> Option<(Option<String>, Vec<String>, Vec<String>)> {
        let paths = self.inputs(rel)?;
        let mut digest = Sha256::new();
        let mut missing = Vec::new();
        for path in &paths {
            match review_path(root, path).and_then(|p| std::fs::read(p).ok()) {
                Some(bytes) if !bytes.is_empty() => {
                    digest.update(path.as_bytes());
                    digest.update([0]);
                    digest.update(Sha256::digest(bytes));
                }
                _ => missing.push(path.clone()),
            }
        }
        let hash = missing
            .is_empty()
            .then(|| digest_prefix(&digest.finalize()));
        Some((hash, paths, missing))
    }
}
