//! Keep private inputs out of report output. The operator still owns the
//! workspace and must keep it isolated from concurrent writers and web hosts.
use super::{Options, Reader};
use std::path::{Path, PathBuf};

pub(super) fn location(path: &Path) -> Result<PathBuf, String> {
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
    if target.starts_with(&file) || (web && file.starts_with(&target)) {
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
    fn directory_origin(&self) -> Result<Option<PathBuf>, String> {
        Ok(self
            .dataset_origin
            .as_deref()
            .map(super::dataset::remote::directory_origin)
            .transpose()?
            .flatten())
    }
    pub(crate) fn protect_output(&self, output: &Path) -> Result<(), String> {
        let directory = self.directory_origin()?;
        for file in self
            .replay_inputs
            .iter()
            .chain(&self.dataset)
            .chain(&self.dataset_origin)
            .chain(&self.dataset_grants)
            .chain(&directory)
        {
            separate(file, output, false)?;
        }
        Ok(())
    }
}

// V1 plan packets live beside the plan. An early error verdict can run
// before the plan or its pins have been validated, so reserve all digest names.
fn protect_packets(o: &Options) -> Result<(), String> {
    let Some(plan) = &o.export.dataset_plan else {
        return Ok(());
    };
    let plan = location(plan)?;
    for output in o.out.iter().chain(&o.html).chain(&o.verdict) {
        let target = location(output)?;
        if target.parent() == plan.parent()
            && target
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("json"))
            && target
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("keep observation packets separate from report output".into());
        }
    }
    Ok(())
}

pub(super) fn check(o: &Options) -> Result<(), String> {
    protect_packets(o)?;
    let directory = o.reader.directory_origin()?;
    if let (Some(dir), Some(plan)) = (&directory, &o.export.dataset_plan)
        && location(plan)?.starts_with(location(dir)?)
    {
        return Err("keep the trusted observation plan outside the dataset origin".into());
    }
    let private = o
        .capture_inputs
        .iter()
        .chain(o.reader.replay_inputs.iter())
        .chain(&o.input_stores)
        .chain(&o.input_plan)
        .chain(&o.input_workers)
        .chain(&o.input_cache)
        .chain(&o.reader.dataset)
        .chain(&o.reader.dataset_origin)
        .chain(&o.reader.dataset_grants)
        .chain(&directory)
        .chain(o.export.paths());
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
