//! `seikika plan`: what a changed manifest would do, to the portal's fixtures or to the data of a
//! running portal.

use crate::client::Target;
use crate::{PlanFormat, fail, portal};
use seikika_derive::plan::PlanDiff;
use seikika_derive::{DerivedState, FullRecompute};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The arguments of `seikika plan`.
#[derive(clap::Args)]
pub struct Options {
    /// The portal with the changed manifest (the "after").
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Compare against this manifest file (the "before"); the portal's manifest is the "after".
    #[arg(long, required_unless_present = "remote")]
    base: Option<PathBuf>,
    /// Use the portal's fixtures (the default).
    #[arg(long)]
    local: bool,
    /// Compare with the manifest and the records of the portal at this URL. It computes the
    /// plan and returns only the difference, which can name anything in the catalog. Needs
    /// an administrator.
    #[arg(long, value_name = "URL", conflicts_with_all = ["base", "local"])]
    remote: Option<String>,
    /// With --remote: personal access token.
    #[arg(long, env = "SEIKIKA_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// With --remote, dev servers only: act as this user.
    #[arg(long = "as", env = "SEIKIKA_AS")]
    as_user: Option<String>,
    /// Output format: Markdown for PR comments, or JSON.
    #[arg(long, value_enum, default_value_t = PlanFormat::Md)]
    format: PlanFormat,
}

/// Plan against the portal at `--remote`, or against the manifest `--base` over the fixtures.
pub fn run(o: &Options) -> ExitCode {
    match (&o.remote, &o.base) {
        (Some(url), _) => {
            let target = Target {
                url: url.trim_end_matches('/').to_owned(),
                token: o.token.clone(),
                as_user: o.as_user.clone(),
            };
            remote(&o.path, &target, o.format)
        }
        (None, Some(base)) => local(&o.path, base, o.format),
        (None, None) => unreachable!("clap requires --base without --remote"),
    }
}

/// Compare with the manifest `base` over the fixtures of the changed portal.
fn local(path: &Path, base: &Path, format: PlanFormat) -> ExitCode {
    compare(path, base).map_or_else(fail, |diff| print(&diff, format, None))
}

fn compare(path: &Path, base: &Path) -> Result<PlanDiff, String> {
    let after = portal::load(path)?;
    let base = seikika_model::load::load(base).map_err(|e| e.to_string())?;
    let base =
        portal::manifest_from(&base).map_err(|e| format!("base manifest is invalid:\n{e}"))?;
    let inputs = seikika_store::load_fixtures(&after.root).map_err(|e| e.to_string())?;
    let before = FullRecompute.recompute(&base, &inputs.snapshot());
    Ok(seikika_derive::plan::diff(
        &base,
        &before,
        &after.manifest,
        &after.derived,
    ))
}

/// Ask the portal at `target` what the manifest in `path` would change there.
fn remote(path: &Path, target: &Target, format: PlanFormat) -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let planned = candidate(path).and_then(|body| rt.block_on(ask(target, &body)));
    planned.map_or_else(fail, |(diff, version)| {
        let data = format!(
            "Compared over the records of {} (version {version}).",
            target.url
        );
        print(&diff, format, Some(&data))
    })
}

/// The manifest as this checkout resolves it. Only the checkout can tell which waivers lapsed.
fn candidate(path: &Path) -> Result<Value, String> {
    let report = seikika_model::validate_portal(path).map_err(|e| e.to_string())?;
    if !report.ok() {
        let errors: Vec<String> = report.errors.iter().map(|d| format!("ERROR {d}")).collect();
        return Err(format!("the portal is invalid:\n{}", errors.join("\n")));
    }
    let source = seikika_model::load::load(path).map_err(|e| e.to_string())?;
    let manifest = portal::manifest_from(&source)?;
    let waivers = manifest.waivers.iter().enumerate();
    let lapsed: Vec<usize> = waivers
        .filter(|(_, waiver)| waiver.lapsed.is_some())
        .map(|(at, _)| at)
        .collect();
    Ok(json!({"manifest": source.document, "lapsed_waivers": lapsed}))
}

async fn ask(target: &Target, body: &Value) -> Result<(PlanDiff, u64), String> {
    let request = reqwest::Client::new().post(format!("{}/v1/plans", target.url));
    let mut answer = target.answer(request.json(body)).await?;
    let version = answer["input_version"].as_u64().unwrap_or_default();
    let diff = serde_json::from_value(answer["plan"].take());
    let diff = diff.map_err(|e| format!("{}: not a plan: {e}", target.url))?;
    Ok((diff, version))
}

fn print(diff: &PlanDiff, format: PlanFormat, data: Option<&str>) -> ExitCode {
    match format {
        PlanFormat::Md => {
            print!("{}", diff.markdown());
            if let Some(data) = data {
                println!("\n{data}");
            }
        }
        PlanFormat::Json => println!("{}", serde_json::to_string_pretty(diff).unwrap()),
    }
    ExitCode::SUCCESS
}
