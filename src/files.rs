use crate::Result;
use ring::digest::{Context, SHA256};
use seikika_core::{Clause, Digest, Subject, sha256, unique};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

/// Read the entire input and include its path in diagnostics.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()).into())
}
/// Persist new bytes without replacing an existing destination.
pub fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    temp.write_all(bytes)?;
    temp.persist_noclobber(path)?;
    Ok(())
}

/// Digest a regular file or a deterministic tree of regular files.
pub fn snapshot(name: &str, root: &Path) -> Result<Subject> {
    if name.trim().is_empty() {
        return Err("blank subject name".into());
    }
    let ty = fs::symlink_metadata(root)?.file_type();
    let sha256 = if ty.is_file() {
        sha256(&read(root)?)
    } else if ty.is_dir() {
        let mut entries = BTreeMap::new();
        for entry in WalkDir::new(root)
            .follow_root_links(false)
            .min_depth(1)
            .into_iter()
            .filter_entry(|e| e.depth() != 1 || e.file_name() != ".git")
        {
            let entry = entry?;
            if entry.file_type().is_dir() {
                continue;
            }
            if !entry.file_type().is_file() {
                return Err(format!("unsupported file: {}", entry.path().display()).into());
            }
            let name = entry
                .path()
                .strip_prefix(root)?
                .to_str()
                .ok_or("non UTF-8 path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            entries.insert(name, entry.into_path());
        }
        let mut hash = Context::new(&SHA256);
        hash.update(b"seikika-tree-v1\0");
        for (key, path) in entries {
            hash.update(&(key.len() as u64).to_be_bytes());
            hash.update(key.as_bytes());
            hash.update(ring::digest::digest(&SHA256, &read(&path)?).as_ref());
        }
        hex::encode(hash.finish())
    } else {
        return Err("expected regular file or directory".into());
    };
    Ok(Subject {
        name: name.into(),
        digest: Digest { sha256 },
        annotations: Default::default(),
    })
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    format: String,
    #[serde(deserialize_with = "unique")]
    clauses: BTreeMap<String, String>,
}
impl Bundle {
    fn validate(&self) -> Result<()> {
        if self.format != "seikika/clauses/v1" || self.clauses.is_empty() {
            return Err("invalid bundle".into());
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        for (file, yaml) in &self.clauses {
            if !(file.ends_with(".yaml") || file.ends_with(".yml"))
                || file.starts_with('.')
                || !file
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
                || !names.insert(file.to_ascii_lowercase())
            {
                return Err(format!("unsafe or duplicate filename: {file}").into());
            }
            let clause = Clause::parse(yaml.as_bytes())?;
            if !ids.insert(clause.id().to_owned()) {
                return Err(format!("duplicate clause: {}", clause.id()).into());
            }
        }
        Ok(())
    }
}

/// Build a deterministic definitions-only bundle and return its digest.
pub fn pack(paths: Vec<PathBuf>, out: &Path) -> Result<String> {
    let mut bundle = Bundle {
        format: "seikika/clauses/v1".into(),
        clauses: BTreeMap::new(),
    };
    for path in paths {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("invalid filename")?;
        if bundle
            .clauses
            .insert(name.into(), String::from_utf8(read(&path)?)?)
            .is_some()
        {
            return Err(format!("duplicate filename: {name}").into());
        }
    }
    bundle.validate()?;
    let bytes = serde_json::to_vec_pretty(&bundle)?;
    create(out, &bytes)?;
    Ok(sha256(&bytes))
}

/// Check the caller's digest and validate all entries before extraction.
pub fn install(bundle: &Path, pin: &str, into: &Path) -> Result<()> {
    let bytes = read(bundle)?;
    if sha256(&bytes) != pin {
        return Err("bundle digest mismatch".into());
    }
    let bundle: Bundle = serde_json::from_slice(&bytes)?;
    bundle.validate()?;
    fs::create_dir(into)?;
    for (name, yaml) in bundle.clauses {
        create(&into.join(name), yaml.as_bytes())?;
    }
    Ok(())
}
