//! File-system-independent rendering of a standard’s Agent Skill and review checklist.

use crate::{
    Manifest,
    manifest::{Rubric, Scorecard},
    markdown::{inline_code, md_links},
    rubrics,
};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
};

/// The checked-in JSON recipe binding one scorecard and guide to an Agent Skill or review rule.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recipe {
    pub name: String,
    description: String,
    pub portal: PathBuf,
    preflight_portal: Option<PathBuf>,
    scorecard: String,
    rubric: Option<String>,
    pub guide: PathBuf,
    pub sections: Vec<String>,
    pub example_entity: String,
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

/// Quote a single argument for a POSIX shell.
pub fn shell_arg(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Render the resolved scope and rule explanations shared by generated skills.
pub fn write_rule_guidance(out: &mut String, card: &Scorecard) {
    writeln!(
        out,
        "Entity {} {}. Scorecard owner {}.",
        if card.target_trait.is_some() {
            "trait"
        } else {
            "kind"
        },
        inline_code(card.target_label()),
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

/// Whether the name follows the Agent Skills naming constraints.
pub fn valid_skill_name(name: &str) -> bool {
    name.len() <= 64
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

impl Recipe {
    /// Check the recipe after JSON deserialization.
    pub fn validate(self) -> Result<Self, String> {
        let r = self;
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

    /// Resolve a non-empty scorecard in an already loaded portal.
    pub fn card<'a>(&self, manifest: &'a Manifest) -> Result<&'a Scorecard, String> {
        manifest
            .scorecards
            .iter()
            .find(|c| c.name == self.scorecard && !c.rules.is_empty())
            .ok_or_else(|| format!("missing or empty scorecard: {}", self.scorecard))
    }

    /// Resolve the recipe’s optional rubric for the selected entity kind.
    pub fn rubric<'a>(
        &self,
        manifest: &'a Manifest,
        card: &Scorecard,
    ) -> Result<Option<&'a Rubric>, String> {
        self.rubric
            .as_ref()
            .map(|name| {
                if name.is_empty() {
                    return Err("provide a rubric name or omit rubric".into());
                }
                rubrics::rubric(manifest, &card.kind, Some(name))
            })
            .transpose()
    }

    /// Bind the scorecard and optional rubric before rendering any guide content.
    pub fn resolve<'a>(&'a self, manifest: &'a Manifest) -> Result<Standard<'a>, String> {
        let card = self.card(manifest)?;
        let rubric = self.rubric(manifest, card)?;
        Ok(Standard {
            recipe: self,
            card,
            rubric,
        })
    }

    /// Produce a shell command for the corresponding assessment brief.
    pub fn brief_command(&self, entity: &str, rubric: &Rubric) -> String {
        format!(
            "seikika assess brief {} --portal {} --rubric {}",
            shell_arg(entity),
            shell_arg(&self.portal.to_string_lossy()),
            shell_arg(&rubric.name)
        )
    }

    /// Extract the authored guide sections in recipe order.
    pub fn guide_sections(&self, guide: &str) -> Result<String, String> {
        let mut excerpts = String::new();
        for title in &self.sections {
            let body = section(guide, title)?.join("\n");
            writeln!(excerpts, "\n{}", body.trim_end()).unwrap();
        }
        Ok(excerpts)
    }
}

/// The standard the recipe selected from the validated manifest.
pub struct Standard<'a> {
    pub recipe: &'a Recipe,
    pub card: &'a Scorecard,
    pub rubric: Option<&'a Rubric>,
}

impl Standard<'_> {
    /// Render the Agent Skills file from resolved, validated sources.
    pub fn skill(&self, recipe: &Path, guide: &str) -> Result<String, String> {
        let card = self.card;
        let spec = self.recipe;
        let digest = Sha256::digest(serde_json::to_vec(card).map_err(|e| e.to_string())?)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let mut out = format!(
            "---\nname: {}\ndescription: {}\n---\n\n# {}\n\nGenerated by `seikika skills compile`. Edit the sources and regenerate.\n\n",
            json!(spec.name),
            json!(spec.description),
            card.title.as_deref().unwrap_or(&card.name)
        );
        if let Some(description) = &card.description {
            writeln!(out, "{description}\n").unwrap();
        }
        writeln!(out, "Before editing, identify the applicable standards using the discovery method your operator authorizes. Use preflight when scope is uncertain. Replace PATH with a checkout-relative file you plan to change.\n\n```sh\nseikika skills preflight PATH --portal {}\n```\n", shell_arg(&spec.preflight_portal.as_ref().unwrap_or(&spec.portal).to_string_lossy())).unwrap();
        let recipe_arg = recipe_arg(recipe);
        writeln!(out, "Read the authoring guidance in `{}` before drafting. After saving an edit, run the following from the repository root. Replace the example entity with the one you changed.\n\n```sh\nseikika skills check {} {}\n```\n",spec.guide.display(),shell_arg(&recipe_arg),shell_arg(&spec.example_entity)).unwrap();
        writeln!(
            out,
            "On error, check the entity ID, working directory and availability of the portal connectors.\n\n## Automated checks\n\nPortal: `{}`. Scorecard: `{}`. Source digest: `sha256:{digest}`.\n",
            spec.portal.display(),
            card.name
        )
        .unwrap();
        write_rule_guidance(&mut out, card);
        if let Some(rubric) = self.rubric {
            writeln!(out, "\n## Assessment\n\nRubric `{}` (sha256:{}). For an entity within its scope, request a brief and review the current artifact against the criteria below. Substitute your entity ID in the command.\n\n```sh\n{}\n```\n", rubric.name, rubrics::rubric_hash(rubric), spec.brief_command(&spec.example_entity, rubric)).unwrap();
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
        out.push_str(&spec.guide_sections(guide)?);
        Ok(out)
    }

    /// The standard as a code reviewer's checklist. A reviewer reads it beside a diff, so it
    /// says first what tools already enforce (comments on those only repeat CI), then gives each
    /// rubric criterion with its passing and failing examples, then the guide's own sections.
    pub fn review_rule(&self, recipe: &Path, guide: &str) -> Result<String, String> {
        let card = self.card;
        let spec = self.recipe;
        let recipe = recipe_arg(recipe);
        let title = card.title.as_deref().unwrap_or(&card.name);
        let mut out = format!(
            "# {title}: review checklist\n\nGenerated by `seikika skills compile {recipe} --format review-rule` from scorecard `{}` in `{}`. Edit the sources and regenerate.\n\n",
            card.name,
            spec.portal.display()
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
        if let Some(rubric) = self.rubric {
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
        out.push_str(&spec.guide_sections(guide)?);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Link;

    fn fixture() -> (Recipe, Manifest, String) {
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/standards-playground");
        let read = |file| std::fs::read_to_string(example.join(file)).unwrap();
        let recipe: Recipe = serde_json::from_str(&read("recipe.json")).unwrap();
        let portal = crate::load::load(&example).unwrap();
        let (manifest, diagnostics) = crate::validate_source(&portal);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        (recipe, manifest.unwrap(), read("README.md"))
    }

    #[test]
    fn outputs_agree_on_scope_rule_and_guide_but_use_their_own_rubric_format() {
        let (mut recipe, mut manifest, _) = fixture();
        recipe.preflight_portal = Some("team's portal.yaml".into());
        recipe.example_entity = "receipt:team's.py".into();
        let recipe = recipe.validate().unwrap();
        let card = &mut manifest.scorecards[0];
        card.applies_to = Some("entity.lines > 0".into());
        let link = Link {
            title: "Size [guide]".into(),
            url: "https://example.com/size".into(),
        };
        card.links.push(link.clone());
        card.rules[0].title = Some("Keep modules short".into());
        card.rules[0].links.push(link);
        let rubric = &mut manifest.rubrics[0];
        rubric.criteria[0].examples[0].reason = Some("  The total is unchanged.  ".into());
        let heading = "## Verify the receipt calculation";
        let guide =
            format!("# Guide\n{heading}\n```md\n{heading}\n```\n### Test the total\n## Excluded\n");
        let compiled = recipe.resolve(&manifest).unwrap();
        let path = Path::new("config/recipe.json");
        let skill = compiled.skill(path, &guide).unwrap();
        let review = compiled.review_rule(path, &guide).unwrap();
        for output in [&skill, &review] {
            assert!(output.contains("entity.lines <= 2"));
            assert!(output.contains("### Test the total"));
            assert!(!output.contains("## Excluded"));
        }
        for text in [
            "Applies when `entity.lines > 0`.",
            "Track `maintainability`.",
            "**Keep modules short**",
            "Rule ID `line-limit`.",
            "[Size guide](https://example.com/size)",
            "'team'\\''s portal.yaml'",
            "'config/recipe.json' 'receipt:team'\\''s.py'",
        ] {
            assert!(skill.contains(text), "{text}");
        }
        assert!(!skill.contains("The total is unchanged"));
        assert!(review.contains("compile config/recipe.json --format review-rule"));
        assert!(review.contains("(The total is unchanged)"));
        assert!(review.contains("Fails: The function subtracts tax from price."));
        let automated = review
            .find("## Enforced by tools")
            .expect("tool-enforced rules");
        let criteria = review.find("## Review criteria").expect("review criteria");
        assert!(automated < criteria);
        assert_eq!(inline_code("`value`"), "`` `value` ``");
    }

    #[test]
    fn invalid_recipe_bindings_and_headings_report_why() {
        let (mut recipe, mut manifest, guide) = fixture();
        recipe.rubric = Some(String::new());
        assert!(
            matches!(recipe.resolve(&manifest), Err(message) if message.contains("provide a rubric name"))
        );

        recipe.rubric = Some("missing-rubric".into());
        assert!(
            matches!(recipe.resolve(&manifest), Err(message) if message.contains("no rubric missing-rubric"))
        );

        recipe.rubric = None;
        let compiled = recipe.resolve(&manifest).unwrap();
        let path = Path::new("recipe.json");
        assert!(
            !compiled
                .skill(path, &guide)
                .unwrap()
                .contains("## Assessment")
        );
        assert!(
            !compiled
                .review_rule(path, &guide)
                .unwrap()
                .contains("## Review criteria")
        );
        assert!(
            compiled
                .skill(path, "# Missing")
                .unwrap_err()
                .contains("missing guide heading")
        );
        let duplicated = format!("{guide}\n## Verify the receipt calculation\nRepeated text.");
        assert!(
            compiled
                .review_rule(path, &duplicated)
                .unwrap_err()
                .contains("ambiguous guide heading")
        );

        manifest.scorecards[0].rules.clear();
        assert!(
            matches!(recipe.resolve(&manifest), Err(message) if message.contains("missing or empty scorecard"))
        );
        recipe.name = "Edit Receipt".into();
        assert!(
            matches!(recipe.validate(), Err(message) if message.contains("invalid Agent Skills name"))
        );

        let (mut recipe, _, _) = fixture();
        recipe.description.clear();
        assert!(
            matches!(recipe.validate(), Err(message) if message.contains("description of 1–1024"))
        );
    }

    #[test]
    fn rubric_identity_covers_legacy_and_revisioned_definitions() {
        let (_, mut manifest, _) = fixture();
        assert_eq!(
            rubrics::rubric(&manifest, "ReceiptModule", None)
                .unwrap()
                .name,
            "receipt-behavior"
        );
        assert!(
            rubrics::rubric(&manifest, "UnknownKind", None)
                .unwrap_err()
                .contains("has no rubric")
        );

        let rubric = &mut manifest.rubrics[0];
        let legacy_hash = rubrics::rubric_hash(rubric);
        rubric.criteria[0].examples.clear();
        assert_eq!(rubrics::rubric_hash(rubric), legacy_hash);
        rubric.criteria[0].revision = Some(1);
        let revisioned_hash = rubrics::rubric_hash(rubric);
        assert_ne!(revisioned_hash, legacy_hash);
        let criterion = &mut rubric.criteria[0];
        criterion.replaces.push(criterion.name.clone());
        criterion.name = "different-name".into();
        assert_eq!(rubrics::rubric_hash(rubric), revisioned_hash);
        rubric.criteria[0].revision = Some(2);
        assert_ne!(rubrics::rubric_hash(rubric), revisioned_hash);

        let mut duplicate = rubric.clone();
        duplicate.name = "second-rubric".into();
        manifest.rubrics.push(duplicate);
        let error = rubrics::rubric(&manifest, "ReceiptModule", None).unwrap_err();
        assert!(error.contains("several rubrics") && error.contains("second-rubric"));
    }
}
