//! Loading a portal for local commands: validated manifest + fixtures → derived state.

use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_model::Manifest;
pub use seikika_serve::manifest::manifest_from;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Overlap compilation of the embedded schema with reading the portal from
/// disk. Validation always requests the same OnceLock, even if spawning a
/// worker is unavailable. Only the first load needs a worker.
pub(crate) fn with_schema<T>(load: impl FnOnce() -> T) -> T {
    static START: std::sync::Once = std::sync::Once::new();
    std::thread::scope(|scope| {
        START.call_once(|| {
            let _ =
                std::thread::Builder::new().spawn_scoped(scope, seikika_model::schema::manifest);
        });
        load()
    })
}

/// A validated local portal and the state derived from its fixtures.
pub struct Local {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub derived: Derived,
    pub fixture_records: BTreeMap<String, BTreeMap<String, usize>>,
    /// The directory of each package the portal includes (D01M99N8QYMHMHDV1N7H97AV9EZ).
    pub packages: Vec<PathBuf>,
    /// Package scorecard to installed fragment and file-local definition pointer.
    pub card_files: BTreeMap<String, (PathBuf, String)>,
}

/// Use the same independent expectations for each isolated fixture population.
pub(crate) fn derive_fixtures(
    root: &Path,
    manifest: &Manifest,
    inputs: &seikika_store::InputSnapshot,
) -> Derived {
    let mut derived = FullRecompute.recompute(manifest, inputs);
    if manifest.scorecards.iter().any(|c| c.reads_execution_gaps()) {
        crate::report::coverage::evaluate(root, manifest, &mut derived);
    }
    derived
}

/// Validate the manifest at `path`, load its fixtures and recompute. Errors are printed as text.
pub fn load(path: &Path) -> Result<Local, String> {
    let report = seikika_model::validate_portal(path).map_err(|e| e.to_string())?;
    if !report.ok() {
        let lines: Vec<String> = report.errors.iter().map(|d| format!("ERROR {d}")).collect();
        return Err(format!(
            "{}\nthe portal {} is invalid; fix the errors above (seikika validate {})",
            lines.join("\n"),
            path.display(),
            path.display()
        ));
    }
    let src = seikika_model::load::load(path).map_err(|e| e.to_string())?;
    let manifest = manifest_from(&src)?;
    let store = seikika_store::load_fixtures(&src.root).map_err(|e| e.to_string())?;
    let snapshot = store.snapshot();
    let mut fixture_records: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for record in &snapshot.records {
        if !record.external_id.trim().is_empty() && record.data.is_object() {
            *fixture_records
                .entry(record.connector.clone())
                .or_default()
                .entry(record.kind.clone())
                .or_default() += 1;
        }
    }
    let derived = derive_fixtures(&src.root, &manifest, &snapshot);
    let card_files = src.document["scorecards"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, c)| {
            let name = c["name"].as_str()?;
            let at = format!("/scorecards/{i}");
            let file = src.package_file(&at)?;
            let (_, pointer) = src.locate(&at);
            Some((name.to_owned(), (file.canonicalize().ok()?, pointer)))
        })
        .collect();
    Ok(Local {
        root: src.root,
        manifest,
        derived,
        fixture_records,
        packages: src.packages,
        card_files,
    })
}
