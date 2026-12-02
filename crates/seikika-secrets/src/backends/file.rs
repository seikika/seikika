//! Mounted secrets directory (`SEIKIKA_SECRETS_DIR` / v1-spec §10.2).

use std::path::{Path, PathBuf};

use crate::backends::SecretBackend;
use crate::bytes::SecretBytes;
use crate::error::SecretError;

/// Resolve secrets from files in a mounted directory.
#[derive(Debug, Clone)]
pub struct FileBackend {
    dir: PathBuf,
}

impl FileBackend {
    /// Use `dir` as the directory containing secret files.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// A mounted secret is one file in the directory, not a path that leaves it.
    fn is_directory_entry(logical: &str) -> bool {
        let mut components = Path::new(logical).components();
        match components.next() {
            Some(std::path::Component::Normal(name)) if components.next().is_none() => {
                name.as_encoded_bytes() == logical.as_bytes()
            }
            _ => false,
        }
    }

    fn candidates(dir: &Path, logical: &str) -> Vec<PathBuf> {
        let upper = logical.to_uppercase().replace('-', "_");
        vec![
            dir.join(logical),
            dir.join(format!("{logical}.txt")),
            dir.join(&upper),
            dir.join(format!("{upper}.txt")),
        ]
    }
}

impl SecretBackend for FileBackend {
    fn name(&self) -> &'static str {
        "file"
    }

    fn get(&self, logical: &str) -> Result<Option<SecretBytes>, SecretError> {
        if !Self::is_directory_entry(logical) || !self.dir.exists() {
            return Ok(None);
        }
        for path in Self::candidates(&self.dir, logical) {
            if path.is_file() {
                let text = std::fs::read_to_string(&path)?;
                // Trim a single trailing newline common in mounted secret files.
                let trimmed = text.strip_suffix('\n').unwrap_or(&text);
                let trimmed = trimmed.strip_suffix('\r').unwrap_or(trimmed);
                return Ok(Some(SecretBytes::new(trimmed.to_owned())));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_logical_and_upper_names() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("jira-app-token"), "tok\n").unwrap();
        let b = FileBackend::new(dir.path());
        assert_eq!(b.get("jira-app-token").unwrap().unwrap().expose(), "tok");

        std::fs::write(dir.path().join("GCP_SA_KEY.txt"), "json").unwrap();
        assert_eq!(b.get("gcp-sa-key").unwrap().unwrap().expose(), "json");
    }

    #[test]
    fn missing_directory_is_absent() {
        let dir = tempfile::tempdir().unwrap();
        let backend = FileBackend::new(dir.path().join("absent"));
        assert!(backend.get("raw-token").unwrap().is_none());
    }

    #[test]
    fn logical_name_cannot_escape_the_secrets_directory() {
        let parent = tempfile::tempdir().unwrap();
        let secrets = parent.path().join("secrets");
        std::fs::create_dir(&secrets).unwrap();
        let outside = parent.path().join("escaped");
        std::fs::write(&outside, "outside\n").unwrap();
        std::fs::create_dir(secrets.join("nested")).unwrap();
        std::fs::write(secrets.join("nested").join("name"), "deep\n").unwrap();
        std::fs::write(secrets.join("inside"), "inside\n").unwrap();
        let backend = FileBackend::new(&secrets);
        assert_eq!(backend.get("inside").unwrap().unwrap().expose(), "inside");
        let absolute = outside.to_str().unwrap();
        assert!(
            backend.get(absolute).unwrap().is_none(),
            "absolute path was read"
        );
        assert!(
            backend.get("../escaped").unwrap().is_none(),
            "relative path was read"
        );
        assert!(
            backend.get("nested/name").unwrap().is_none(),
            "subdirectory was read"
        );
    }
}
