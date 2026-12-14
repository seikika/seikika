//! Print the policy revision for a trusted, fully staged portal before deployment.
//! Run after manifest transformations, with no further seed or model overrides.
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("expected portal path")?);
    let source = seikika_model::load::load(&path)?;
    let (manifest, errors) = seikika_model::validate_source(&source);
    if !errors.is_empty() {
        return Err("invalid staged manifest".into());
    }
    let model = manifest
        .ok_or("missing manifest")?
        .authz
        .ok_or("expected a protected portal")?
        .model;
    let dsl = std::fs::read_to_string(source.root.join(model))?;
    let parsed = seikika_authz::fga_dsl::to_json(&dsl)?;
    println!(
        "{}",
        seikika_api::state::policy_hash(&source.document, Some(&parsed))
    );
    Ok(())
}
