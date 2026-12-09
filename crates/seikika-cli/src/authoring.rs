//! Compile owner-reviewed guidance and evaluate a draft using its own portal.
mod preflight;
pub(crate) mod publish;
pub(crate) use preflight::definitions;

use clap::{Args, Subcommand, ValueEnum};
use seikika_model::standard_docs::{Recipe, shell_arg, valid_skill_name, write_rule_guidance};
use serde_json::json;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Arguments for compiling and using standard-derived skills.
#[derive(Args)]
pub struct Options {
    #[command(subcommand)]
    command: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Discover standards for one checkout-relative file or catalog entity before editing.
    Preflight(preflight::Options),
    /// Render a package standard as Markdown, an Agent Skill, or a JSON index entry.
    Publish(publish::Options),
    /// Print a portable SKILL.md derived from the recipe, guide and loaded scorecard, or with
    /// `--format review-rule` the same standard as a code reviewer's checklist.
    Compile {
        /// Recipe JSON, relative to the checkout root. Run from that root.
        recipe: PathBuf,
        /// Install the generated <name>/SKILL.md (a review rule: <name>.md) under this directory.
        #[arg(long, conflicts_with = "check")]
        out_dir: Option<PathBuf>,
        /// Compare an installed SKILL.md (or <name>.md) with the compiled bytes. Exit 1 if
        /// missing or stale.
        #[arg(long)]
        check: Option<PathBuf>,
        /// What to compile: an agent skill, or a review rule for a code reviewer such as Open
        /// Code Review (a Markdown checklist its `rule.json` can name).
        #[arg(long, value_enum, default_value_t = Format::Skill)]
        format: Format,
    },
    /// Score one working-tree entity with the recipe's portal and print its rules and evidence.
    Check {
        /// Recipe JSON, relative to the checkout root. Run from that root.
        recipe: PathBuf,
        /// Entity ID, for example site-page:npm/site/src/content/docs/agents/reads.md.
        entity: String,
    },
}

/// The two renderings of one recipe.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    /// An Agent Skills SKILL.md: the procedure, the automated checks and the assessment.
    Skill,
    /// A reviewer's checklist: the rules tools already enforce, then the criteria to judge.
    ReviewRule,
}

impl Format {
    /// Where an installed copy lives, relative to the output directory.
    fn installed(self, name: &str) -> PathBuf {
        match self {
            Format::Skill => Path::new(name).join("SKILL.md"),
            Format::ReviewRule => PathBuf::from(format!("{name}.md")),
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn load_recipe(path: &Path) -> Result<Recipe, String> {
    serde_json::from_str::<Recipe>(&read(path)?)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .validate()
}

fn compile(
    recipe: PathBuf,
    check: Option<PathBuf>,
    out_dir: Option<PathBuf>,
    format: Format,
) -> Result<ExitCode, String> {
    let specification = load_recipe(&recipe)?;
    let absolute = fs::canonicalize(&recipe).map_err(|e| e.to_string())?;
    let root = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let relative = absolute
        .strip_prefix(root)
        .map_err(|_| "place the recipe inside the checkout and run from its root")?;
    let src = seikika_model::load::load(&specification.portal).map_err(|e| e.to_string())?;
    let manifest = crate::portal::manifest_from(&src)?;
    let standard = specification.resolve(&manifest)?;
    let guide = read(&specification.guide)?;
    let body = match format {
        Format::Skill => standard.skill(relative, &guide)?,
        Format::ReviewRule => standard.review_rule(relative, &guide)?,
    };
    let installed = format.installed(&specification.name);
    if let Some(dir) = out_dir {
        let path = dir.join(&installed);
        let parent = path.parent().unwrap_or(&dir).to_path_buf();
        fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o666));
        }
        let mut tmp = builder.tempfile_in(&parent).map_err(|e| e.to_string())?;
        tmp.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
        tmp.persist(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}", path.display());
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(path) = check {
        if !path.ends_with(&installed) {
            return Err(format!("check the installed {}", installed.display()));
        }
        match fs::read(&path) {
            Ok(contents) if contents == body.as_bytes() => {}
            Ok(_) => {
                eprintln!("compiled output differs: {}", path.display());
                return Ok(ExitCode::FAILURE);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("missing compiled output: {}", path.display());
                return Ok(ExitCode::FAILURE);
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    } else {
        print!("{body}");
    }
    Ok(ExitCode::SUCCESS)
}

fn check(recipe: PathBuf, entity: String) -> Result<ExitCode, String> {
    let r = load_recipe(&recipe)?;
    r.guide_sections(&read(&r.guide)?)?;
    let (root, manifest, d) = crate::report::live(&r.portal, false, &[])?;
    let card = r.card(&manifest)?;
    let score = d
        .scores
        .get(&card.name)
        .and_then(|rows| rows.get(&entity))
        .ok_or_else(|| {
            format!(
                "no {} score for {entity}; check the ID and working directory",
                card.name
            )
        })?;
    // An explicit false selector yields a known entity with no rule runs.
    // Evaluation errors instead produce per-rule unknown outcomes.
    let skipped = score.rules.is_none() && score.level == "skipped";
    let mut findings = Vec::new();
    let empty = Default::default();
    let outcomes = match &score.rules {
        Some(outcomes) => {
            for rule in &card.rules {
                let status = outcomes
                    .get(&rule.name)
                    .map(String::as_str)
                    .unwrap_or("unknown");
                if status != "pass" {
                    findings.push(json!({"rule":rule.name,"status":status,"evidence":score.evidence.get(&rule.name),"fix":rule.fix}));
                }
            }
            outcomes
        }
        None if skipped => &empty,
        None => return Err("no rule outcomes for this entity".into()),
    };
    let exit = if skipped {
        ExitCode::from(2)
    } else if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    };
    let mut result = json!({
        "entity": entity,
        "scorecard": card.name,
        "level": score.level,
        "rules": outcomes,
        "findings": findings,
        "manualReview": {
            "guide": r.guide,
            "sections": r.sections,
            "status": "requires-review"
        }
    });
    if skipped {
        result["scope"] = json!({"state":"outside","selector":card.applies_to,"owner":card.owner});
    }
    if let Some(rubric) = r.rubric(&manifest, card)? {
        let subject = d
            .entities
            .get(&entity)
            .ok_or_else(|| format!("no entity {entity}"))?;
        let mut review = crate::assess::local_review(&root, &manifest, rubric, subject, &entity);
        if review["state"] != "not-applicable" {
            review["briefCommand"] = json!(r.brief_command(&entity, rubric));
        }
        if review["verdict"] == "pass" {
            result["manualReview"]["status"] = json!("reviewed");
        }
        result["assessment"] = review;
    }
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    Ok(exit)
}

/// Execute the requested skill operation and report configuration errors on stderr.
pub fn run(o: Options) -> ExitCode {
    let result = match o.command {
        Operation::Preflight(options) => preflight::run(options),
        Operation::Publish(options) => publish::run(options),
        Operation::Compile {
            recipe,
            check,
            out_dir,
            format,
        } => compile(recipe, check, out_dir, format),
        Operation::Check { recipe, entity } => check(recipe, entity),
    };
    result.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}
