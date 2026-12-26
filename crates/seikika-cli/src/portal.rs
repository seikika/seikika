//! Loading a portal for local commands: validated manifest + fixtures → derived state.

use seikika_derive::{Derived, DerivedState, FullRecompute};
use seikika_model::Manifest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A validated local portal and the state derived from its fixtures.
pub struct Local {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub derived: Derived,
    pub fixture_records: BTreeMap<String, BTreeMap<String, usize>>,
    /// The directory of each package the portal includes (D01M99N8QYMHMHDV1N7H97AV9EZ).
    pub packages: Vec<PathBuf>,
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
    Ok(Local {
        root: src.root,
        manifest,
        derived,
        fixture_records,
        packages: src.packages,
    })
}

/// The typed manifest of a loaded source, or its diagnostics (each naming the file it is in).
pub fn manifest_from(src: &seikika_model::Source) -> Result<Manifest, String> {
    let (m, errors) = seikika_model::validate_source(src);
    match m {
        Some(mut m) if errors.is_empty() => {
            mark_lapsed(&mut m, &src.root, &seikika_derive::utc_ymd_today());
            // Once per process: a command can load the manifest more than once.
            static WARNED: std::sync::Mutex<std::collections::BTreeSet<String>> =
                std::sync::Mutex::new(std::collections::BTreeSet::new());
            for w in &m.waivers {
                if let Some(why) = &w.lapsed {
                    let line = format!(
                        "WARN waiver for {}/{} on {} ({}) no longer applies: {why}",
                        w.scorecard, w.rule, w.entity, w.decision
                    );
                    if WARNED.lock().map_or(true, |mut s| s.insert(line.clone())) {
                        eprintln!("{line}");
                    }
                }
            }
            Ok(m)
        }
        _ => Err(errors
            .iter()
            .map(|d| format!("ERROR {d}"))
            .collect::<Vec<_>>()
            .join("\n")),
    }
}

/// Mark each waiver that no longer holds: past its `expires` day, or a file in `until` no longer
/// has its pinned SHA-256 (D01M8Z2FXGPT86NTKBEAVKGYMW1). A lapsed waiver waives nothing, so the
/// rule fails again and the ratchet asks for a decision. Dates compare as `YYYY-MM-DD` text.
pub fn mark_lapsed(m: &mut Manifest, root: &Path, today: &str) {
    for w in &mut m.waivers {
        w.lapsed = if let Some(day) = w.expires.as_deref().filter(|day| *day < today) {
            Some(format!("expired after {day}"))
        } else {
            w.until.iter().find_map(|pin| {
                let now = std::fs::read(root.join(&pin.file))
                    .map(|bytes| crate::install::hex(&bytes))
                    .unwrap_or_default();
                (now != pin.sha256).then(|| format!("{} changed", pin.file))
            })
        };
    }
}
