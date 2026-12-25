//! Independent CEL suite inventories. Only score observations cross set boundaries.
use crate::portal::Local;
use seikika_derive::{Derived, DerivedState, FullRecompute, testing};
use std::sync::Arc;

/// Load one set at a time. The portal's default store never seeds a named set.
pub(crate) fn visit(
    local: &Local,
    mut evaluate: impl FnMut(&str, &[String], Arc<Derived>) -> Result<(), String>,
) -> Result<(), String> {
    let sets = seikika_model::messages::fixture_sets(&local.root, &local.manifest.tests)
        .map_err(|e| e.to_string())?;
    for (name, files) in sets {
        let derived = if name.is_empty() {
            local.derived.clone()
        } else {
            let root = local.root.join("fixture-sets").join(&name);
            let store = seikika_store::load_fixtures(&root)
                .map_err(|e| format!("fixture set {name}: {e}"))?;
            FullRecompute.recompute(&local.manifest, &store.snapshot())
        };
        evaluate(&name, &files, Arc::new(derived))?;
    }
    Ok(())
}

/// Keep the source file and label named cases in both CLI formats.
pub(crate) fn run(
    local: &Local,
) -> Result<(Vec<testing::TestResult>, Vec<seikika_derive::Diagnostic>), String> {
    let mut results = Vec::new();
    let mut diagnostics = local.derived.diagnostics.clone();
    visit(local, |name, files, state| {
        let mut cases = testing::run(&local.root, files, state.clone())?;
        if !name.is_empty() {
            for case in &mut cases {
                case.suite = format!("[{name}] {}", case.suite);
            }
            diagnostics.extend(state.diagnostics.iter().cloned().map(|mut d| {
                d.location = format!("[{name}] {}", d.location);
                d
            }));
        }
        results.extend(cases);
        Ok(())
    })?;
    Ok((results, diagnostics))
}
