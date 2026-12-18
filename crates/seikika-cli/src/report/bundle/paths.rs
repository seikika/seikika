//! Keep private inputs out of report output. The operator still owns the
//! workspace and must keep it isolated from concurrent writers and web hosts.
use super::{Options, Reader};
use std::path::{Path, PathBuf};

fn location(path: &Path) -> Result<PathBuf, String> {
    if let Ok(meta) = path.symlink_metadata() {
        if meta.is_symlink() {
            return Err("use a direct path for private inputs and outputs".into());
        }
        #[cfg(unix)]
        if meta.is_file() {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() != 1 {
                return Err("private input and output files must not be hard linked".into());
            }
        }
        return path.canonicalize().map_err(|e| e.to_string());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path.file_name().ok_or("invalid input or output path")?;
    Ok(parent.canonicalize().map_err(|e| e.to_string())?.join(name))
}

fn separate(private: &Path, output: &Path, web: bool) -> Result<(), String> {
    let file = location(private)?;
    let target = location(output)?;
    if file == target || (web && file.starts_with(&target)) {
        return Err("keep private inputs outside all report outputs".into());
    }
    if web && target.exists() {
        // An existing file or link anywhere in the upload tree might itself
        // expose a private snapshot, including a different capture attempt.
        for item in walkdir::WalkDir::new(target) {
            if !item.map_err(|e| e.to_string())?.file_type().is_dir() {
                return Err("use a new or empty web directory with private inputs".into());
            }
        }
    }
    Ok(())
}

impl Reader {
    pub(crate) fn protect_output(&self, output: &Path) -> Result<(), String> {
        if let Some(file) = &self.replay_inputs {
            separate(file, output, false)?;
        }
        Ok(())
    }
}

pub(super) fn check(o: &Options) -> Result<(), String> {
    let private = o
        .capture_inputs
        .iter()
        .chain(o.reader.replay_inputs.iter())
        .chain(&o.input_stores);
    for file in private {
        location(file)?;
        if let Some(out) = &o.out {
            separate(file, out, o.output.as_deref() == Some("web"))?;
        }
        for other in o.html.iter().chain(&o.verdict) {
            separate(file, other, false)?;
        }
    }
    Ok(())
}
