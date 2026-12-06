//! Compile owner-reviewed guidance and evaluate a draft using its own portal.
mod preflight;
pub(crate) mod publish;
pub(crate) use preflight::definitions;

use clap::{Args, Subcommand, ValueEnum};
use seikika_api::assess;
use seikika_model::manifest::{Rubric, Scorecard};

use crate::report::{inline_code, md_links};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fmt::Write;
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Recipe {
    name: String,
    description: String,
    portal: PathBuf,
    preflight_portal: Option<PathBuf>,
    scorecard: String,
    rubric: Option<String>,
    guide: PathBuf,
    sections: Vec<String>,
    example_entity: String,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn section<'a>(guide: &'a str, title: &str) -> Result<Vec<&'a str>, String> {
    let mut found = false;
    let mut collecting = false;
    let mut body = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in guide.lines() {
        let trimmed = line.trim_start();
        let first = trimmed.chars().next();
        if matches!(first, Some('`' | '~')) {
            let c = first.unwrap();
            let len = trimmed.chars().take_while(|&x| x == c).count();
            if let Some((marker, n)) = fence {
                if marker == c && len >= n && trimmed[len..].trim().is_empty() {
                    fence = None;
                }
            } else if len >= 3 {
                fence = Some((c, len));
            }
        } else if fence.is_none() && (line.starts_with("## ") || line.starts_with("# ")) {
            collecting = line.strip_prefix("## ").is_some_and(|h| h.trim() == title);
            if collecting && found {
                return Err(format!("ambiguous guide heading: {title}"));
            }
            found |= collecting;
        }
        if collecting {
            body.push(line);
        }
    }
    if !found {
        return Err(format!("missing guide heading: {title}"));
    }
    Ok(body)
}

/// The recipe path as a reader types it from the checkout root, with `/` on every platform.
fn recipe_arg(recipe: &Path) -> String {
    recipe
        .iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn shell_arg(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Render the resolved scope and rule explanations once per compiled skill.
fn write_rule_guidance(out: &mut String, card: &Scorecard) {
    writeln!(
        out,
        "Entity kind {}. Scorecard owner {}.",
        inline_code(&card.kind),
        inline_code(&card.owner)
    )
    .unwrap();
    if let Some(scope) = &card.applies_to {
        writeln!(out, "Applies when {}.", inline_code(scope)).unwrap();
    }
    if let Some(track) = &card.track {
        writeln!(out, "Track {}.", inline_code(track)).unwrap();
    }
    if !card.links.is_empty() {
        writeln!(out, "See {}.", md_links(&card.links)).unwrap();
    }
    for rule in &card.rules {
        writeln!(
            out,
            "\n- **{}** ({})",
            rule.title.as_deref().unwrap_or(&rule.name),
            rule.level
        )
        .unwrap();
        if rule.title.is_some() {
            writeln!(out, "  Rule ID {}.", inline_code(&rule.name)).unwrap();
        }
        writeln!(out, "  Passes when {}.", inline_code(&rule.check)).unwrap();
        if let Some(why) = &rule.rationale {
            writeln!(out, "  Why: {why}").unwrap();
        }
        if let Some(fix) = &rule.fix {
            writeln!(out, "  On failure: {fix}").unwrap();
        }
        if !rule.links.is_empty() {
            writeln!(out, "  See {}.", md_links(&rule.links)).unwrap();
        }
    }
}

fn valid_skill_name(name: &str) -> bool {
    name.len() <= 64
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

impl Recipe {
    fn load(path: &Path) -> Result<Self, String> {
        let r: Self =
            serde_json::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        if !valid_skill_name(&r.name) {
            return Err("invalid Agent Skills name".into());
        }
        if r.description.trim().is_empty()
            || r.description.chars().count() > 1024
            || r.sections.is_empty()
            || r.example_entity.trim().is_empty()
        {
            return Err(
                "provide a description of 1–1024 characters, a guide section and an example entity"
                    .into(),
            );
        }
        Ok(r)
    }

    fn card<'a>(&self, manifest: &'a seikika_model::Manifest) -> Result<&'a Scorecard, String> {
        manifest
            .scorecards
            .iter()
            .find(|c| c.name == self.scorecard && !c.rules.is_empty())
            .ok_or_else(|| format!("missing or empty scorecard: {}", self.scorecard))
    }

    fn rubric<'a>(
        &self,
        manifest: &'a seikika_model::Manifest,
        card: &Scorecard,
    ) -> Result<Option<&'a Rubric>, String> {
        self.rubric
            .as_ref()
            .map(|name| {
                if name.is_empty() {
                    return Err("provide a rubric name or omit rubric".into());
                }
                assess::rubric(manifest, &card.kind, Some(name))
            })
            .transpose()
    }

    fn brief_command(&self, entity: &str, rubric: &Rubric) -> String {
        format!(
            "seikika assess brief {} --portal {} --rubric {}",
            shell_arg(entity),
            shell_arg(&self.portal.to_string_lossy()),
            shell_arg(&rubric.name)
        )
    }

    fn guide_sections(&self) -> Result<String, String> {
        let guide = read(&self.guide)?;
        let mut excerpts = String::new();
        for title in &self.sections {
            let body = section(&guide, title)?.join("\n");
            writeln!(excerpts, "\n{}", body.trim_end()).unwrap();
        }
        Ok(excerpts)
    }

    fn compile(&self, recipe: &Path) -> Result<String, String> {
        let src = seikika_model::load::load(&self.portal).map_err(|e| e.to_string())?;
        let manifest = crate::portal::manifest_from(&src)?;
        let card = self.card(&manifest)?;
        let digest = Sha256::digest(serde_json::to_vec(card).map_err(|e| e.to_string())?)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let mut out = format!(
            "---\nname: {}\ndescription: {}\n---\n\n# {}\n\nGenerated by `seikika skills compile`. Edit the sources and regenerate.\n\n",
            json!(self.name),
            json!(self.description),
            card.title.as_deref().unwrap_or(&card.name)
        );
        if let Some(description) = &card.description {
            writeln!(out, "{description}\n").unwrap();
        }
        writeln!(out, "Before editing, identify the applicable standards using the discovery method your operator authorizes. Use preflight when scope is uncertain. Replace PATH with a checkout-relative file you plan to change.\n\n```sh\nseikika skills preflight PATH --portal {}\n```\n", shell_arg(&self.preflight_portal.as_ref().unwrap_or(&self.portal).to_string_lossy())).unwrap();
        let recipe_arg = recipe_arg(recipe);
        writeln!(out, "Read the authoring guidance in `{}` before drafting. After saving an edit, run the following from the repository root. Replace the example entity with the one you changed.\n\n```sh\nseikika skills check {} {}\n```\n",self.guide.display(),shell_arg(&recipe_arg),shell_arg(&self.example_entity)).unwrap();
        writeln!(
            out,
            "On error, check the entity ID, working directory and availability of the portal connectors.\n\n## Automated checks\n\nPortal: `{}`. Scorecard: `{}`. Source digest: `sha256:{digest}`.\n",
            self.portal.display(),
            card.name
        )
        .unwrap();
        write_rule_guidance(&mut out, card);
        if let Some(rubric) = self.rubric(&manifest, card)? {
            writeln!(out, "\n## Assessment\n\nRubric `{}` (sha256:{}). For an entity within its scope, request a brief and review the current artifact against the criteria below. Substitute your entity ID in the command.\n\n```sh\n{}\n```\n", rubric.name, assess::rubric_hash(rubric), self.brief_command(&self.example_entity, rubric)).unwrap();
            for criterion in &rubric.criteria {
                writeln!(
                    out,
                    "- **{}**. {} {}",
                    criterion.name,
                    criterion.question,
                    criterion.guidance.as_deref().unwrap_or("")
                )
                .unwrap();
            }
        }
        out.push_str("\nComplete the following guide checks separately. A passing score covers the automated rules above.\n");
        out.push_str(&self.guide_sections()?);
        Ok(out)
    }

    /// The standard as a code reviewer's checklist. A reviewer reads it beside a diff, so it
    /// says first what tools already enforce (comments on those only repeat CI), then gives each
    /// rubric criterion with its passing and failing examples, then the guide's own sections.
    fn review_rule(&self, recipe: &str) -> Result<String, String> {
        let src = seikika_model::load::load(&self.portal).map_err(|e| e.to_string())?;
        let manifest = crate::portal::manifest_from(&src)?;
        let card = self.card(&manifest)?;
        let title = card.title.as_deref().unwrap_or(&card.name);
        let mut out = format!(
            "# {title}: review checklist\n\nGenerated by `seikika skills compile {recipe} --format review-rule` from scorecard `{}` in `{}`. Edit the sources and regenerate.\n\n",
            card.name,
            self.portal.display()
        );
        if let Some(description) = &card.description {
            writeln!(out, "{description}\n").unwrap();
        }
        writeln!(out, "## Enforced by tools: do not comment on these\n\nCI fails a change that breaks one of these rules, and a tool reports the exact finding. A review comment that repeats one adds nothing; spend the review on the criteria after this list.\n").unwrap();
        for rule in &card.rules {
            write!(
                out,
                "- **{}**: passes when {}.",
                rule.name,
                inline_code(&rule.check)
            )
            .unwrap();
            if let Some(fix) = &rule.fix {
                write!(out, " {fix}").unwrap();
            }
            out.push('\n');
        }
        if let Some(rubric) = self.rubric(&manifest, card)? {
            writeln!(out, "\n## Review criteria\n\nJudge the changed lines against each criterion. Comment where a change fails one: name the criterion, cite the line, and say what would make it pass. A failed criterion blocks the change; mark any other comment as a suggestion. These criteria cover code comments and tests as well as code.").unwrap();
            for criterion in &rubric.criteria {
                writeln!(out, "\n### {}\n\n{}", criterion.name, criterion.question).unwrap();
                if let Some(guidance) = &criterion.guidance {
                    writeln!(out, "\n{guidance}").unwrap();
                }
                if !criterion.examples.is_empty() {
                    out.push('\n');
                }
                for example in &criterion.examples {
                    let verdict = if example.verdict == "pass" {
                        "Passes"
                    } else {
                        "Fails"
                    };
                    write!(out, "- {verdict}: {}", example.case.trim()).unwrap();
                    if let Some(reason) = &example.reason {
                        write!(out, " ({})", reason.trim().trim_end_matches('.')).unwrap();
                    }
                    out.push('\n');
                }
            }
        }
        out.push_str(&self.guide_sections()?);
        Ok(out)
    }
}

fn compile(
    recipe: PathBuf,
    check: Option<PathBuf>,
    out_dir: Option<PathBuf>,
    format: Format,
) -> Result<ExitCode, String> {
    let specification = Recipe::load(&recipe)?;
    let absolute = fs::canonicalize(&recipe).map_err(|e| e.to_string())?;
    let root = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let relative = absolute
        .strip_prefix(root)
        .map_err(|_| "place the recipe inside the checkout and run from its root")?;
    let body = match format {
        Format::Skill => specification.compile(relative)?,
        Format::ReviewRule => specification.review_rule(&recipe_arg(relative))?,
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
    let r = Recipe::load(&recipe)?;
    r.guide_sections()?;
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
