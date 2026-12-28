//! Example and experiment write-ups (`README.md` under `examples/` and `experiments/`, plus
//! `docs/examples`), read statically (docs/design/example-standards.md).
//!
//! One record per document. Facts only: whether its relative links exist, whether it names a
//! command that checks it, and whether it points at a design doc or a decision. Thresholds live
//! in the manifest. The reference portal's `expected/` outputs are not regenerated here.

use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn analyse(root: &Path, rel: &str, decisions: &BTreeSet<String>) -> Value {
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let title = text
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or("")
        .trim()
        .to_owned();
    json!({
        "path": rel,
        "title": title,
        "lines": text.lines().count() as i64,
        "commandLines": command_lines(&text),
        "missingFiles": missing_links(root, rel, &text),
        "citesDesign": cites_design(root, rel, &text, decisions),
        "secretHits": secrets(rel, &text),
    })
}

/// Lines whose code, in a fence or in backticks, runs something. A sentence that mentions Python
/// is not a command.
fn command_lines(text: &str) -> i64 {
    let command = compile(
        r"(?i)(\b(cargo|npm|pnpm|yarn|pytest|python3?|node|bash|fga)\s+\S|\bmise\s+run\s|\bseikika\s+(validate|test|report|plan|build|derive)|(^|\s)\./[\w./-]*\w|\w\.(py|sh)\s+\w)",
    );
    let span = compile("`([^`]+)`");
    let mut fenced = false;
    let mut count = 0;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            count += i64::from(command.is_match(line));
        } else {
            count += i64::from(span.captures_iter(line).any(|c| command.is_match(&c[1])));
        }
    }
    count
}

/// Whether the write-up points at a document under `docs/` that exists, or at a recorded
/// decision. Another site's `/docs/` address, or a name such as `d1`, is neither.
fn cites_design(root: &Path, rel: &str, text: &str, decisions: &BTreeSet<String>) -> bool {
    let is_document = |path: &str| {
        path != rel
            && path.starts_with("docs/")
            && path.ends_with(".md")
            && root.join(path).is_file()
    };
    seikika_connect::facts::markdown::local_markdown_paths(text)
        .any(|target| is_document(&resolve(rel, &target)))
        || compile(r"docs/[\w./-]+\.md")
            .find_iter(text)
            .any(|path| is_document(path.as_str()))
        || compile(r"\b(D\d{1,4}|D[0-9A-HJKMNP-TV-Z]{26})\b")
            .find_iter(text)
            .any(|id| decisions.contains(id.as_str()))
}

fn missing_links(root: &Path, rel: &str, text: &str) -> Vec<String> {
    let mut missing = Vec::new();
    for target in seikika_connect::facts::markdown::local_markdown_paths(text) {
        let path = resolve(rel, &target);
        if !root.join(&path).exists() {
            missing.push(target);
        }
    }
    missing.sort();
    missing.dedup();
    missing
}

fn resolve(file: &str, target: &str) -> String {
    let base = Path::new(file).parent().unwrap_or(Path::new(""));
    let mut parts: Vec<&str> = base
        .components()
        .map(|c| c.as_os_str().to_str().unwrap_or(""))
        .filter(|s| !s.is_empty())
        .collect();
    for part in target.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn secrets(rel: &str, text: &str) -> Vec<String> {
    seikika_connect::facts::hygiene::secrets(rel, text)
}

fn compile(pat: &str) -> Regex {
    Regex::new(pat).unwrap_or_else(|_| panic!("static regex {pat}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn decisions() -> BTreeSet<String> {
        BTreeSet::from(["D2".to_owned()])
    }

    struct Tmp(std::path::PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str, files: &[(&str, &str)]) -> Tmp {
        let root =
            std::env::temp_dir().join(format!("seikika-example-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        Tmp(root)
    }

    #[test]
    fn markdown_link_forms_resolve_and_examples_in_code_stay_unchecked() {
        let body = r#"# Reference

[Working file](<other file.md> "example")
[Missing file](./gone.md "example")
See [a referenced file][ref].

[ref]: ./missing-reference.md

```md
[Demonstration link](./code-only.md)
```
"#;
        let tmp = scratch(
            "link-forms",
            &[
                ("examples/demo/README.md", body),
                ("examples/demo/other file.md", "# A real target"),
            ],
        );
        assert_eq!(
            analyse(&tmp.0, "examples/demo/README.md", &decisions())["missingFiles"],
            json!(["./gone.md", "./missing-reference.md"])
        );
    }

    #[test]
    fn a_write_up_that_links_and_names_a_check_cites_the_design() {
        let body =
            "# Reference\n\nSee [the spec](../../docs/v1-spec.md) (D2).\n\n`seikika validate`\n";
        let tmp = scratch(
            "good",
            &[
                ("examples/demo/README.md", body),
                ("docs/v1-spec.md", "# Spec\n"),
            ],
        );
        let rec = analyse(&tmp.0, "examples/demo/README.md", &decisions());
        assert_eq!(rec["title"], "Reference");
        assert_eq!(rec["missingFiles"], json!([]));
        assert!(rec["commandLines"].as_i64().unwrap() >= 1);
        assert_eq!(rec["citesDesign"], true);
    }

    #[test]
    fn a_mention_is_neither_a_command_nor_a_citation() {
        let facts = |body: &str| {
            let tmp = scratch(
                "mention",
                &[
                    ("examples/demo/README.md", body),
                    ("docs/design/demo.md", "# Design\n"),
                ],
            );
            let rec = analyse(&tmp.0, "examples/demo/README.md", &decisions());
            (
                rec["commandLines"].as_i64().unwrap(),
                rec["citesDesign"] == true,
            )
        };
        for text in [
            "Installed: Python 3.12 and Node 24.",
            "`demo` needs Python 3.12.",
            "See https://example.com/docs/setup.md and the docs/ folder.",
            "Arm d2 follows docs/design/absent.md, D9999.",
            "| `python` | a language |",
            "The files are in `../other/results`.",
        ] {
            assert_eq!(facts(text), (0, false), "{text}");
        }
        assert_eq!(facts("Run `python3 check.py`."), (1, false));
        assert_eq!(facts("```sh\nmise run check\n./verify.sh\n```"), (2, false));
        assert_eq!(facts("It shows docs/design/demo.md."), (0, true));
        assert_eq!(
            facts("It shows [this](../../docs/design/demo.md)."),
            (0, true)
        );
        assert_eq!(facts("It shows D2."), (0, true));
    }

    #[test]
    fn a_broken_link_and_a_secret_are_named() {
        let body = "# Spec\n\nSee [missing](nope.md).\nAKIAIOSFODNN7EXAMPLE\n";
        let tmp = scratch("bad", &[("docs/examples/unsafe.md", body)]);
        let rec = analyse(&tmp.0, "docs/examples/unsafe.md", &decisions());
        assert_eq!(rec["commandLines"], 0);
        assert_eq!(rec["missingFiles"], json!(["nope.md"]));
        assert_eq!(rec["citesDesign"], false);
        assert_eq!(
            rec["secretHits"],
            json!(["docs/examples/unsafe.md:4 aws-access-key"])
        );
    }

    #[test]
    fn the_reference_portal_names_its_checks_and_the_actions_spec_does_not() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let portal = analyse(&root, "examples/reference-portal/README.md", &decisions());
        assert_eq!(portal["missingFiles"], json!([]));
        assert!(portal["commandLines"].as_i64().unwrap() >= 1);
        assert_eq!(portal["citesDesign"], true);
        let spec = analyse(
            &root,
            "examples/reference-portal/actions/README.md",
            &decisions(),
        );
        assert_eq!(spec["missingFiles"], json!([]));
        assert_eq!(spec["commandLines"], 0);
    }
}
