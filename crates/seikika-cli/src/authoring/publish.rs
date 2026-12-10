//! Render the policy and its package-authored procedure from one resolved scorecard.

use super::{read, shell_arg, write_rule_guidance};
use clap::{Args, ValueEnum};
use seikika_model::{
    Manifest,
    manifest::{GuidancePreflight, Scorecard, StandardGuidance},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Args)]
pub(super) struct Options {
    /// Local scorecard name, after package parameters and aliases are resolved.
    scorecard: String,
    /// Portal directory or manifest.
    #[arg(long, default_value = ".seikika")]
    portal: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "reference")]
    format: Format,
    /// Exit 1 if this generated file is missing or stale.
    #[arg(long)]
    check: Option<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Reference,
    Skill,
    Json,
}

fn digest(value: &impl serde::Serialize) -> String {
    let mut output = String::from("sha256:");
    for byte in Sha256::digest(serde_json::to_vec(value).expect("guidance serializes")) {
        write!(output, "{byte:02x}").unwrap();
    }
    output
}

fn preflight_subject(guide: &StandardGuidance) -> (&'static [&'static str], &'static str) {
    match guide.preflight.unwrap_or(GuidancePreflight::Path) {
        GuidancePreflight::Path => (&["PATH"], "replace PATH with the file to check"),
        GuidancePreflight::Entity => (
            &["--entity", "ENTITY"],
            "replace ENTITY with the catalog ID of the subject to check",
        ),
    }
}

pub(super) fn index(m: &Manifest, card: &Scorecard, portal: &Path) -> Option<Value> {
    let guide = card.guidance.as_ref()?;
    let rubric = guide.rubric.as_deref().and_then(|name| {
        m.rubrics
            .iter()
            .find(|r| r.name == name && r.kind == card.kind)
    });
    let portal_arg = portal.to_string_lossy();
    let render = |format: &str| {
        json!([
            "seikika", "skills", "publish", card.name, "--portal", portal_arg, "--format", format
        ])
    };
    let (subject, _) = preflight_subject(guide);
    let mut preflight = vec!["seikika", "skills", "preflight"];
    preflight.extend_from_slice(subject);
    preflight.extend_from_slice(&["--portal", portal_arg.as_ref()]);
    Some(seikika_api::report::with_scorecard_target(
        m,
        card,
        json!({
            "format": "seikika-standard-guidance/v1",
            "id": guide.id,
            "source": guide.source,
            "sourceDigest": digest(guide),
            "bindingDigest": digest(&(card, rubric)),
            "scorecard": card.name,
            "owner": card.owner,
            "kind": card.kind,
            "description": guide.description,
            "selector": card.applies_to,
            "rules": card.rules,
            "rubric": rubric,
            "referenceAnchor": format!("guidance-for-{}", card.name),
            "referenceCommand": render("reference"),
            "skillCommand": render("skill"),
            "preflightCommand": preflight,
        }),
    ))
}

/// The same package prose appears in the standalone reference and the portal's STANDARD.md.
pub(crate) fn reference_section(out: &mut String, card: &Scorecard) {
    if let Some(guide) = &card.guidance {
        writeln!(
            out,
            "### Guidance for {}\n\n{}\n",
            card.name,
            guide.procedure.trim()
        )
        .unwrap();
    }
}

fn render(m: &Manifest, card: &Scorecard, portal: &Path, format: Format) -> Result<String, String> {
    let guide = card
        .guidance
        .as_ref()
        .ok_or_else(|| format!("{} has no published guidance", card.name))?;
    let metadata = index(m, card, portal).expect("the card has guidance");
    if matches!(format, Format::Json) {
        return serde_json::to_string_pretty(&metadata)
            .map(|s| s + "\n")
            .map_err(|e| e.to_string());
    }
    let mut out = String::new();
    if matches!(format, Format::Skill) {
        if !super::valid_skill_name(&card.name) {
            return Err(format!("{} is not a valid Agent Skills name", card.name));
        }
        writeln!(
            out,
            "---\nname: {}\ndescription: {}\n---\n",
            json!(card.name),
            json!(guide.description)
        )
        .unwrap();
    }
    let title = card.title.as_deref().unwrap_or(&card.name);
    writeln!(
        out,
        "# {title}\n\nStandard `{}`. Scorecard `{}`.",
        guide.id, card.name
    )
    .unwrap();
    if let Some(origin) = &guide.source {
        writeln!(
            out,
            "Package `{}` version `{}`, guidance file `{}`.",
            origin.package, origin.version, origin.file
        )
        .unwrap();
    }
    writeln!(
        out,
        "Source digest `{}`. Binding digest `{}`.\n",
        metadata["sourceDigest"].as_str().expect("a digest string"),
        metadata["bindingDigest"].as_str().expect("a digest string")
    )
    .unwrap();
    for paragraph in [&card.description, &card.rationale].into_iter().flatten() {
        writeln!(out, "{}\n", paragraph.trim()).unwrap();
    }
    let (subject, instructions) = preflight_subject(guide);
    writeln!(out, "## Check an assignment\n\nFrom the consumer checkout, {instructions}. Inspect the matching scorecard's state and the local consumer checks.\n\n```sh\nseikika skills preflight {} --portal {}\n```\n", subject.join(" "), shell_arg(&portal.to_string_lossy())).unwrap();
    write_rule_guidance(&mut out, card);
    if let Some(name) = &guide.rubric {
        let rubric = seikika_api::assess::rubric(m, &card.kind, Some(name))?;
        writeln!(out, "\n## Review with {name}\n\nReplace ENTITY with the subject ID. Read the brief and cite the evidence for each verdict.\n\n```sh\nseikika assess brief ENTITY --portal {} --rubric {}\n```", shell_arg(&portal.to_string_lossy()), shell_arg(name)).unwrap();
        for criterion in &rubric.criteria {
            writeln!(
                out,
                "\n- **{}**. {} {}",
                criterion.name,
                criterion.question,
                criterion.guidance.as_deref().unwrap_or("")
            )
            .unwrap();
        }
    }
    writeln!(out).unwrap();
    reference_section(&mut out, card);
    Ok(out)
}

pub(super) fn run(options: Options) -> Result<ExitCode, String> {
    options
        .portal
        .to_str()
        .ok_or("use a UTF-8 portal path to publish guidance")?;
    let source = seikika_model::load::load(&options.portal).map_err(|e| e.to_string())?;
    let model = crate::portal::manifest_from(&source)?;
    let card = model
        .scorecards
        .iter()
        .find(|card| card.name == options.scorecard)
        .ok_or_else(|| format!("no scorecard {}", options.scorecard))?;
    let output = render(&model, card, &options.portal, options.format)?;
    if let Some(path) = options.check {
        return Ok(if read(&path).as_deref() == Ok(output.as_str()) {
            ExitCode::SUCCESS
        } else {
            eprintln!("{} is missing or stale", path.display());
            ExitCode::FAILURE
        });
    }
    print!("{output}");
    Ok(ExitCode::SUCCESS)
}
