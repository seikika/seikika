//! Agent instruction files (`AGENTS.md` and the aliases harnesses still read), read statically
//! (docs/design/agents-md-standards.md).
//!
//! One record per file. Facts only: whether it is the canonical `AGENTS.md` or an alias that
//! points at one, whether its relative links exist, whether a canonical file says how to test
//! and where decisions live, whether those check commands appear in a workflow, and a size.
//! Thresholds live in the manifest.

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use regex::Regex;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn analyse(root: &Path, rel: &str, workflows: &str) -> Value {
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let name = Path::new(rel)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let canonical = name == "AGENTS.md";
    json!({
        "path": rel,
        "name": name,
        "canonical": canonical,
        "lines": text.lines().count() as i64,
        "commandLines": command_lines(&text),
        "pointsAtAgents": text.contains("AGENTS.md"),
        "mentionsDecisions": decision_link(root, rel, &text),
        "ciMissingCommands": ci_missing(&text, workflows),
        "missingFiles": seikika_connect::facts::markdown::links_in(root, rel, &text).1,
        "hiddenChars": seikika_connect::facts::hygiene::hidden_count(&text) + seikika_connect::facts::hygiene::html_comments(&text),
        "secretHits": secrets(rel, &text),
    })
}

/// Backtick invocations (`cargo test`, `seikika validate`, `python scripts/…`) whose tool and
/// subcommand do not appear in `workflows`, and `mise run <task>` calls whose full task name does
/// not (`mise::expand` adds the tasks CI runs through others). Table rows are the track index, not
/// the check procedure, so a command that exists only there is not required to run in CI.
fn ci_missing(text: &str, workflows: &str) -> Vec<String> {
    let tick = compile(r"`([^`]{1,400})`");
    let inv = compile(
        r"(?i)^(?:(?:\./)?(?:target/debug/)?)?(cargo|npm|pnpm|yarn|pytest|python3?|fga|seikika)\s+([A-Za-z][A-Za-z0-9-]*)",
    );
    let task = compile(r"^mise\s+run\s+(?:-{1,2}[A-Za-z-]+\s+)*([A-Za-z0-9][A-Za-z0-9:_.-]*)");
    let low = workflows.to_lowercase();
    let mut missing = Vec::new();
    for cap in tick.captures_iter(text) {
        let start = cap.get(0).map(|m| m.start()).unwrap_or(0);
        let line_at = text[..start].rfind('\n').map_or(0, |i| i + 1);
        let line = text[line_at..].lines().next().unwrap_or("");
        if line.trim_start().starts_with('|') {
            continue;
        }
        let body = cap
            .get(1)
            .map(|m| m.as_str().trim().lines().next().unwrap_or("").trim())
            .unwrap_or("");
        // A task name must match whole; a tool's subcommand is a prefix (`pnpm check` of
        // `pnpm check:coupling`), as before tasks.
        let (needle, found) = if let Some(hit) = task.captures(body) {
            let needle = format!("mise run {}", hit[1].to_lowercase());
            let found = mentions(&low, &needle);
            (needle, found)
        } else if let Some(hit) = inv.captures(body) {
            let needle = format!("{} {}", hit[1].to_lowercase(), hit[2].to_lowercase());
            let found = low.contains(&needle);
            (needle, found)
        } else {
            continue;
        };
        if !found {
            missing.push(needle);
        }
    }
    missing.sort();
    missing.dedup();
    missing
}

/// Whether `needle` occurs in `text` as whole words: `mise run check` is not `mise run check:ui`.
fn mentions(text: &str, needle: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '.' | '-');
    text.match_indices(needle)
        .any(|(at, _)| !text[at + needle.len()..].starts_with(word))
}

fn command_lines(text: &str) -> i64 {
    let invocation = compile(
        r"^(?:mise exec -- )?(?:(?:\./)?(?:target/debug/)?)?(?:(?:cargo|npm|pnpm|yarn|go|make|just|uv|bun|gradle|mvn|seikika)\s+[A-Za-z0-9_./-]+|mise\s+run\s+[A-Za-z0-9:_.-]+|pytest(?:\s|$))",
    );
    let mut fenced = false;
    let mut count = 0;
    for event in Parser::new(text) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => fenced = true,
            Event::End(TagEnd::CodeBlock) => fenced = false,
            Event::Code(cmd) => count += i64::from(invocation.is_match(cmd.trim_start())),
            Event::Text(block) if fenced => {
                count += block
                    .lines()
                    .filter(|line| invocation.is_match(line.trim_start()))
                    .count() as i64;
            }
            _ => {}
        }
    }
    count
}

fn decision_link(root: &Path, rel: &str, text: &str) -> bool {
    let dir = Path::new(rel).parent().unwrap_or(Path::new(""));
    Parser::new(text).any(|event| {
        let Event::Start(Tag::Link { dest_url, .. }) = event else {
            return false;
        };
        let target = dest_url
            .split('#')
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        target
            .split('/')
            .any(|part| matches!(part, "decisions" | "decisions.md"))
            && !target.contains("://")
            && seikika_connect::facts::markdown::resolves(root, dir, target)
    })
}

fn secrets(rel: &str, text: &str) -> Vec<String> {
    seikika_connect::facts::hygiene::secrets(rel, text)
}

fn compile(pat: &str) -> Regex {
    Regex::new(pat).unwrap_or_else(|_| panic!("static regex {pat}"))
}

pub(super) fn measure(input: &crate::Input) -> Result<(), String> {
    let root = &input.root;
    let text = input
        .selected("workflows")?
        .filter_map(|p| std::fs::read_to_string(root.join(p)).ok())
        .collect::<Vec<_>>();
    let workflows = crate::mise::expand(root, &text.join("\n"));
    for rel in input.selected("agentDocs")? {
        crate::emit("agent-doc", rel, &analyse(root, rel, &workflows));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Tmp(std::path::PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str, files: &[(&str, &str)]) -> Tmp {
        let root =
            std::env::temp_dir().join(format!("seikika-agents-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        Tmp(root)
    }

    #[test]
    fn a_canonical_file_that_links_and_says_how_to_test() {
        let body = "# Agents\n\nSee [decisions](docs/decisions.md).\n\nRun `cargo test`.\n";
        let tmp = scratch(
            "good",
            &[("AGENTS.md", body), ("docs/decisions.md", "# Decisions\n")],
        );
        let rec = analyse(&tmp.0, "AGENTS.md", "run: cargo test\n");
        assert_eq!(rec["canonical"], true);
        assert_eq!(rec["missingFiles"], json!([]));
        assert!(rec["commandLines"].as_i64().unwrap() >= 1);
        assert_eq!(rec["mentionsDecisions"], true);
        assert_eq!(rec["secretHits"], json!([]));
    }

    #[test]
    fn an_alias_must_point_at_agents_and_a_broken_link_is_named() {
        let tmp = scratch(
            "alias",
            &[(
                "CLAUDE.md",
                "See [missing](docs/nope.md).\nAKIAIOSFODNN7EXAMPLE\n",
            )],
        );
        let rec = analyse(&tmp.0, "CLAUDE.md", "");
        assert_eq!(rec["canonical"], false);
        assert_eq!(rec["pointsAtAgents"], false);
        assert_eq!(rec["missingFiles"], json!(["docs/nope.md"]));
        assert_eq!(rec["secretHits"], json!(["CLAUDE.md:2 aws-access-key"]));
    }

    #[test]
    fn prose_is_not_a_build_command_or_a_decision_link() {
        let body = "# Seikika\n\nThis project does not use npm. See docs/decisions.\n";
        let tmp = scratch("prose", &[("AGENTS.md", body)]);
        let record = analyse(&tmp.0, "AGENTS.md", "");
        assert_eq!(record["commandLines"], 0);
        assert_eq!(record["mentionsDecisions"], false);
        assert_eq!(
            command_lines("Run `go test ./...`.\n\n```sh\nmake check\n```\n"),
            2
        );
    }

    #[test]
    fn instruction_links_use_the_document_checker_and_count_hidden_comments() {
        let body = "See [the decision log][log].\n\n[log]: docs/decisions/\n\n```md\n[example](missing.md)\n```\n\n<!-- internal note -->\n";
        let tmp = scratch(
            "links",
            &[
                ("AGENTS.md", body),
                ("docs/decisions/README.md", "# Decisions\n"),
            ],
        );
        let record = analyse(&tmp.0, "AGENTS.md", "");
        assert_eq!(record["missingFiles"], json!([]));
        assert_eq!(record["mentionsDecisions"], true);
        assert_eq!(record["hiddenChars"], 1);
    }

    #[test]
    fn the_files_in_this_repo_are_canonical_or_a_short_pointer() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let workflows = std::fs::read_dir(root.join(".github/workflows"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .collect::<Vec<_>>()
            .join("\n");
        let workflows = crate::mise::expand(&root, &workflows);
        let agents = analyse(&root, "AGENTS.md", &workflows);
        assert_eq!(agents["canonical"], true);
        assert_eq!(agents["missingFiles"], json!([]));
        assert!(agents["commandLines"].as_i64().unwrap() >= 1);
        assert_eq!(agents["mentionsDecisions"], true);
        assert_eq!(agents["ciMissingCommands"], json!([]));
        assert!(agents["lines"].as_i64().unwrap() <= 500);
        let claude = analyse(&root, "CLAUDE.md", &workflows);
        assert_eq!(claude["canonical"], false);
        assert_eq!(claude["pointsAtAgents"], true);
        assert_eq!(claude["missingFiles"], json!([]));
        assert!(claude["lines"].as_i64().unwrap() <= 30);
    }

    #[test]
    fn a_check_command_missing_from_workflows_is_named_and_a_cursor_rule_is_an_alias() {
        let body = "# Agents\n\nRun `cargo test`, `pnpm check:coupling`, `seikika nope`, `mise run check` and `mise run lint`.\n| Operator | `seikika dev` |\n";
        let tmp = scratch(
            "ci",
            &[("AGENTS.md", body), (".cursorrules", "See AGENTS.md\n")],
        );
        let agents = analyse(
            &tmp.0,
            "AGENTS.md",
            "cargo test\npnpm check:coupling\nmise run check:ui\nmise run lint\n",
        );
        assert_eq!(
            agents["ciMissingCommands"],
            json!(["mise run check", "seikika nope"])
        );
        assert_eq!(agents["commandLines"], 6);
        let alias = analyse(&tmp.0, ".cursorrules", "");
        assert_eq!(alias["canonical"], false);
        assert_eq!(alias["pointsAtAgents"], true);
    }
}
