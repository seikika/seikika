//! `seikika resolve`: what a file is, what owns it and what checks it, from the portal's
//! `languages` section and the checkout alone (D01M9CRSW2S96VQCG91H9CDSGZN). With `--records` it is
//! the reserved `seikika-languages` connector's job, and prints the whole checkout as records.

use seikika_languages::{Resolver, checkout_root, files, records};
use seikika_model::languages::Languages;
use serde_json::json;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Files to resolve, relative to the working directory. They need not exist yet.
    #[arg(value_name = "PATH", required_unless_present = "records")]
    paths: Vec<PathBuf>,
    /// The portal directory or manifest whose `languages` section applies. Without one, files
    /// still get a language and units, and no profile.
    #[arg(long, default_value = ".seikika")]
    portal: PathBuf,
    /// Print every file's language and every unit of the checkout as connector records (NDJSON)
    /// instead: the `seikika-languages` connector runs this.
    #[arg(long, conflicts_with = "paths")]
    records: bool,
}

/// The portal's `languages` section and the checkout it applies to.
fn policy(portal: &Path) -> Result<(Languages, PathBuf), String> {
    let has_portal = portal.exists();
    if !has_portal {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        return Ok((Languages::default(), checkout_root(&here, None)));
    }
    // Only the `languages` section: merging the includes is cheap, while compiling and checking
    // the whole manifest would cost most of a resolution. `seikika validate` checks the rest.
    let source = seikika_model::load::load(portal).map_err(|e| e.to_string())?;
    let cfg: Languages = match source.document.get("languages") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("languages: {e}"))?,
        None => Languages::default(),
    };
    let root = checkout_root(&source.root, cfg.root.as_deref());
    Ok((cfg, root))
}

/// `path`, given from the working directory, relative to `root`, without touching the disk.
pub(crate) fn relative(path: &Path, root: &Path) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let absolute = normalize(&cwd.join(path));
    let root = root
        .canonicalize()
        .unwrap_or_else(|_| normalize(&cwd.join(root)));
    let rel = match absolute.strip_prefix(&root) {
        Ok(rel) => rel.to_path_buf(),
        // The working directory may sit under a symlink the root's canonical form resolves.
        Err(_) => cwd
            .canonicalize()
            .ok()
            .and_then(|c| {
                normalize(&c.join(path))
                    .strip_prefix(&root)
                    .ok()
                    .map(Path::to_path_buf)
            })
            .ok_or_else(|| {
                format!(
                    "{} is outside the checkout {}",
                    path.display(),
                    root.display()
                )
            })?,
    };
    let text = rel.to_string_lossy().replace('\\', "/");
    if text.is_empty() || root.join(&rel).is_dir() {
        return Err(format!("{}: give a file, not a directory", path.display()));
    }
    Ok(text)
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(crate) fn run(o: Options) -> Result<ExitCode, String> {
    let (cfg, root) = policy(&o.portal)?;
    if o.records {
        let list = files(&root);
        let resolver = Resolver::with_files(&root, cfg, &list)?;
        for (kind, id, data) in records(&resolver, &list) {
            println!(
                "{}",
                json!({"type": "record", "kind": kind, "externalId": id, "data": data})
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    let resolver = Resolver::new(&root, cfg)?;
    let mut answers = Vec::new();
    for p in &o.paths {
        answers.push(resolver.resolve(&relative(p, &root)?)?);
    }
    let out = json!({
        "format": "seikika-resolution/v1",
        "root": root,
        "portal": o.portal.exists().then_some(&o.portal),
        "paths": answers,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(ExitCode::SUCCESS)
}
