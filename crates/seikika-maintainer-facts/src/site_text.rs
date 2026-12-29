//! What a docs page asks the reader to install, type and read (docs/design/site-standards.md):
//! Seikika releases it pins or calls the latest, shell lines too wide to read in a code block,
//! and the filler words the style guide bans. Facts only. The manifest decides the levels.

use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// Widest shell line a reader can take in without scrolling the code block.
pub(crate) const COMMAND_WIDTH: usize = 100;

/// Longest command, its continuation lines joined, before a reader should get it in steps.
pub(crate) const COMMAND_LENGTH: usize = 160;

/// Fence languages whose every line is a command.
const SHELLS: &[&str] = &["sh", "bash", "shell", "zsh", "powershell", "pwsh", "ps1"];
/// Fence languages that mix prompts (`$ `) with output.
const SESSIONS: &[&str] = &["console", "shellsession"];

/// Ways a page names a Seikika release: what a reader pins or installs, and claims about what is
/// released. Each captures the major and minor version.
static RELEASE_MENTIONS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // `seikika: "0.2"` (manifest header) and `seikika-version: "0.2.1"` (report Action).
        r#"(?i)\bseikika(?:-version)?["']?\s*:\s*["']?v?(\d+)\.(\d+)"#,
        // mise: `seikika-connector-runner = { version = "0.2.1", … }`.
        r#"(?i)\bseikika[\w-]*\s*=\s*\{[^}]*\bversion\s*=\s*["']v?(\d+)\.(\d+)"#,
        // mise and package references: `github:seikika/seikika[…]@0.2.1`, `…/packages/sarif@v0.4.0`.
        r"(?i)\bgithub:seikika/seikika[^\s@]*@v?(\d+)\.(\d+)",
        // Links into a release: `github.com/seikika/seikika/tree/v0.4.0/…`.
        r"(?i)github\.com/seikika/seikika/(?:tree|blob|releases/tag|releases/download)/v(\d+)\.(\d+)",
        // Prose: `Seikika 0.2`, `Seikika CLI v0.6.0`.
        r"(?i)\bseikika(?: cli)? v?(\d+)\.(\d+)\b",
        // Prose: `the v0.4.0 CLI`, `the 0.2 source build`, `a source-built 0.2 CLI`.
        r"(?i)\bv(\d+)\.(\d+)(?:\.\d+)? (?:source|cli|release|checkout|track)\b",
        r"(?i)\b(\d+)\.(\d+)(?:\.\d+)? source[- ](?:build|install|cli|track)\b",
        r"(?i)\bsource-built v?(\d+)\.(\d+)",
        // Claims about what is released: `the first release after 0.5.0`, `on main after v0.6.0`,
        // `the latest is v0.5.0`, `On v0.6.0, doctor also …`.
        r"(?i)\breleases? after v?(\d+)\.(\d+)",
        r"(?i)\bmain(?:`)?(?: branch)? after v?(\d+)\.(\d+)",
        r"(?i)\blatest(?: release| tag)? is \[?v?(\d+)\.(\d+)",
        r"(?i)\bon v(\d+)\.(\d+)",
    ]
    .iter()
    .map(|p| Regex::new(p).unwrap_or_else(|_| panic!("static regex {p}")))
    .collect()
});

/// Filler and hype the style guide bans (npm/site/src/content/docs/maintainers/writing.md).
static FILLER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(simply|obviously|basically|seamless(?:ly)?|robust|powerful|leverag(?:e|es|ed|ing)|out of the box|under the hood|in order to|needless to say|it'?s worth noting|very|really)\b",
    )
    .unwrap_or_else(|_| panic!("static filler regex"))
});

static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"`[^`]*`|\]\([^)]*\)|“[^”]*”|<[^>]+>|https?://\S+")
        .unwrap_or_else(|_| panic!("static inline-markup regex"))
});

/// The workspace's release as major and minor, from the root `Cargo.toml`'s `[workspace.package]`.
pub(crate) fn current_release(root: &Path) -> Option<(u64, u64)> {
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in cargo.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[workspace.package]";
        } else if in_package && let Some(value) = line.strip_prefix("version") {
            let value = value
                .trim_start()
                .strip_prefix('=')?
                .trim()
                .trim_matches('"');
            let mut parts = value.split('.');
            return Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?));
        }
    }
    None
}

/// Only an explicit notice on every entry in a minor line can retire it.
/// Missing history or a later shipped patch keeps the usual one-minor limit.
fn unshipped(notes: &str, major: u64, minor: u64) -> bool {
    let prefix = format!("## {major}.{minor}.");
    let mut found_initial = false;
    let mut lines = notes.lines();
    while let Some(line) = lines.next() {
        let Some(patch) = line.strip_prefix(&prefix) else {
            continue;
        };
        if patch.parse::<u64>().is_err() {
            return false;
        }
        let notice = lines.clone().find(|s| !s.is_empty());
        if !notice.is_some_and(|s| s.starts_with("**No portable release.** ")) {
            return false;
        }
        found_initial |= patch == "0";
    }
    found_initial
}

/// The previous installable minor is valid during a bump. Release history
/// travels with the source, including in shallow checkouts without tags.
pub(crate) fn stale_releases(text: &str, root: &Path) -> Vec<String> {
    let notes = std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap_or_default();
    release_hits(text, current_release(root), &notes)
}

/// Whether the words just before the match give the version to something else, as in `The
/// repository's latest release is 0.19.0` on a page that compares Seikika with it.
fn of_another_product(line: &str, caps: &regex::Captures) -> bool {
    let before = caps.get(0).map_or("", |m| &line[..m.start()]).trim_end();
    before
        .strip_suffix("'s")
        .or_else(|| before.strip_suffix("’s"))
        .and_then(|owner| owner.split_whitespace().next_back())
        .is_some_and(|owner| !owner.to_ascii_lowercase().contains("seikika"))
}

fn release_hits(text: &str, current: Option<(u64, u64)>, notes: &str) -> Vec<String> {
    let Some((major, minor)) = current else {
        return Vec::new();
    };
    let mut oldest = minor.saturating_sub(1);
    while oldest > 0 && unshipped(notes, major, oldest) {
        oldest -= 1;
    }
    let mut hits = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let mut seen = Vec::new();
        for re in RELEASE_MENTIONS.iter() {
            for caps in re.captures_iter(line) {
                let (Some(a), Some(b)) = (caps.get(1), caps.get(2)) else {
                    continue;
                };
                if of_another_product(line, &caps) {
                    continue;
                }
                let (Ok(a), Ok(b)) = (a.as_str().parse::<u64>(), b.as_str().parse::<u64>()) else {
                    continue;
                };
                let skipped = a == major && b < minor && b > oldest;
                if ((a, b) < (major, oldest) || skipped) && !seen.contains(&(a, b)) {
                    seen.push((a, b));
                    hits.push(format!(
                        "line {}: {a}.{b} in `{}`, current release {major}.{minor}",
                        n + 1,
                        snippet(&caps[0])
                    ));
                }
            }
        }
    }
    hits
}

/// Command lines in shell code blocks wider than [`COMMAND_WIDTH`] that could break at a space,
/// and commands longer than [`COMMAND_LENGTH`] with their continuation lines joined. A line that
/// is one long token, such as a URL, passes: there is nowhere to break it.
pub(crate) fn long_command_lines(text: &str) -> Vec<String> {
    let mut scan = CommandScan::default();
    for (n, line) in text.lines().enumerate() {
        scan.line(n + 1, line);
    }
    scan.close_command();
    scan.hits
}

/// The state of [`long_command_lines`] between lines.
#[derive(Default)]
struct CommandScan {
    hits: Vec<String>,
    /// The open fence's marker and its shell language (empty for any other language).
    fence: Option<(String, &'static str)>,
    /// The previous command line ended with a continuation.
    continued: bool,
    /// The open command: its first line, line count and length with continuations joined.
    command: Option<(usize, usize, usize)>,
}

impl CommandScan {
    fn line(&mut self, n: usize, line: &str) {
        let trimmed = line.trim_start();
        let Some((marker, lang)) = &self.fence else {
            self.fence = fence_opening(trimmed);
            self.continued = false;
            return;
        };
        if trimmed.trim_end() == marker.as_str() {
            self.close_command();
            self.fence = None;
            return;
        }
        let command = if SESSIONS.contains(lang) {
            self.continued || ["$ ", "> ", "PS> "].iter().any(|p| trimmed.starts_with(p))
        } else {
            SHELLS.contains(lang)
        };
        let width = line.chars().count();
        if command && width > COMMAND_WIDTH && trimmed.trim().contains(char::is_whitespace) {
            self.hits.push(format!("line {n}: {width} characters"));
        }
        if !self.continued {
            self.close_command();
        }
        self.continued = command && (line.ends_with('\\') || line.ends_with('`'));
        if command && !trimmed.starts_with('#') {
            let part = trimmed.trim_end().trim_end_matches(['\\', '`']).trim();
            let (_, lines, length) = self.command.get_or_insert((n, 0, 0));
            *lines += 1;
            *length += part.chars().count() + usize::from(*lines > 1);
        }
    }

    fn close_command(&mut self) {
        if let Some((start, lines, length)) = self.command.take()
            && length > COMMAND_LENGTH
        {
            self.hits.push(format!(
                "line {start}: one command of {length} characters over {lines} lines"
            ));
        }
    }
}

/// A fence that opens on this line: its marker (three or more backticks or tildes) and its
/// language when that is a shell, else an empty language.
fn fence_opening(trimmed: &str) -> Option<(String, &'static str)> {
    let mark = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let marker: String = trimmed.chars().take_while(|c| *c == mark).collect();
    if marker.len() < 3 {
        return None;
    }
    let info = trimmed[marker.len()..].trim();
    let lang = info
        .split(|c: char| c.is_whitespace() || c == '{')
        .next()
        .unwrap_or("");
    let lang = SHELLS
        .iter()
        .chain(SESSIONS)
        .find(|l| l.eq_ignore_ascii_case(lang))
        .copied()
        .unwrap_or("");
    Some((marker, lang))
}

/// Filler words in the page's prose: outside code blocks, inline code, link targets and quotes
/// (the style guide quotes the words it bans).
pub(crate) fn filler_words(text: &str) -> Vec<String> {
    let mut hits = Vec::new();
    let mut in_fence = false;
    let mut in_frontmatter = text.starts_with("---");
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if in_frontmatter {
            if n > 0 && trimmed.trim_end() == "---" {
                in_frontmatter = false;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.starts_with("import ") {
            continue;
        }
        let prose = INLINE.replace_all(line, " ");
        for m in FILLER.find_iter(&prose) {
            hits.push(format!("line {}: \"{}\"", n + 1, m.as_str()));
        }
    }
    hits
}

fn snippet(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= 60 {
        return text.to_owned();
    }
    let cut: String = text.chars().take(59).collect();
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_comes_from_the_workspace_package() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Cargo.toml"),
            "[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2024\"\nversion = \"0.7.0\"\n",
        )
        .unwrap();
        assert_eq!(current_release(tmp.path()), Some((0, 7)));
        assert_eq!(current_release(&tmp.path().join("missing")), None);
    }

    #[test]
    fn only_a_documented_gap_preserves_the_previous_installable_minor() {
        let page = "Seikika 0.16 and Seikika 0.17";
        let gap = "## 0.18.0\n\n**No portable release.** Only npm shipped.";
        let hits = |notes| release_hits(page, Some((0, 19)), notes);
        assert_eq!(hits(gap).len(), 1);
        assert!(hits(gap)[0].contains("0.16 in"));
        assert_eq!(release_hits("Seikika 0.18", Some((0, 19)), gap).len(), 1);
        assert_eq!(hits("").len(), 2);
        assert_eq!(
            hits("## 0.18.0\n\nText about **No portable release.** here.").len(),
            2
        );
        assert_eq!(hits(&format!("{gap}\n## 0.18.1\n\nPatch")).len(), 2);
        assert_eq!(release_hits(page, Some((0, 20)), gap).len(), 2);
    }

    #[test]
    fn pins_and_claims_older_than_the_previous_release_are_stale() {
        let page = "\
You need Seikika 0.2 and the runner.
          seikika-version: \"0.2.1\"
  seikika: \"0.6\"
seikika-connector-runner = { version = \"0.2.1\", matching = \"seikika-connector-runner-\" }
mise use --global 'github:seikika/seikika[matching=seikika-cli-]@0.7.0'
- package: github:seikika/seikika/packages/sarif@v0.4.0
Use the [0.2 source CLI](/start/install/) or a source-built 0.3 CLI.
It ships in the first Seikika release after 0.5.0.
Actions are not yet in a release; the latest is v0.5.0.
On v0.6.0, `doctor` also lists the connector.
Releases up to 0.5.0 read assessments with the Workspace connector.
uses: actions/checkout@abc # v5.0.0 release
The Singer specification 0.3.0 CLI.
";
        let hits = release_hits(page, Some((0, 7)), "");
        let lines: Vec<&str> = hits.iter().map(|h| h.split(':').next().unwrap()).collect();
        assert_eq!(
            lines,
            [
                "line 1", "line 2", "line 4", "line 6", "line 7", "line 7", "line 8", "line 9"
            ],
            "{hits:#?}"
        );
        assert_eq!(hits[0], "line 1: 0.2 in `Seikika 0.2`, current release 0.7");
        assert!(release_hits(page, None, "").is_empty());
    }

    #[test]
    fn the_latest_release_of_another_product_is_not_a_seikika_release() {
        let page = "\
The repository's latest release is 0.19.0; the YAML itself says `version: 0.3.2`.
Airbyte’s latest is 0.19.0.
Seikika's latest release is 0.19.0.
The latest release is 0.19.0.
";
        let hits = release_hits(page, Some((0, 21)), "");
        let lines: Vec<&str> = hits.iter().map(|h| h.split(':').next().unwrap()).collect();
        assert_eq!(lines, ["line 3", "line 4"], "{hits:#?}");
    }

    #[test]
    fn a_wide_breakable_shell_line_is_too_long() {
        let long = format!("seikika report .seikika {}", "--flag value ".repeat(8));
        let url = format!("  https://example.com/{}", "a".repeat(100));
        let page = format!(
            "```sh\n{long}\n{url}\n```\n\n```yaml\n{long}\n```\n\n```console\n$ {long}\n{long}\n```\n\n````bash\n```\n{long}\n````\n"
        );
        let hits = long_command_lines(&page);
        assert_eq!(hits.len(), 3, "{hits:#?}");
        assert!(hits[0].starts_with("line 2: 128 characters"), "{hits:#?}");
        assert!(hits[1].starts_with("line 11:"), "{hits:#?}");
        assert!(hits[2].starts_with("line 17:"), "{hits:#?}");
    }

    #[test]
    fn a_long_command_wrapped_over_lines_is_still_too_long() {
        let part = format!("  --flag {} \\", "v".repeat(40));
        let page =
            format!("```sh\nseikika run \\\n{part}\n{part}\n{part}\n  --last\necho short\n```\n");
        assert_eq!(
            long_command_lines(&page),
            ["line 2: one command of 162 characters over 5 lines"]
        );
        let short = "```sh\nseikika report \\\n  --ci\necho done\n```\n";
        assert!(long_command_lines(short).is_empty());
    }

    #[test]
    fn session_continuations_count_as_the_command() {
        let long = "x ".repeat(60);
        let page = format!("```console\n$ seikika report \\\n{long}\n{long}\n```\n");
        assert_eq!(long_command_lines(&page), ["line 3: 120 characters"]);
    }

    #[test]
    fn filler_in_prose_is_reported_but_code_links_and_quotes_are_not() {
        let page = "---\ntitle: Simply\n---\nYou can simply run it. It is very fast.\n\
`simply` and [a guide](https://example.com/robust) and “obviously” are fine.\n\
```sh\necho simply\n```\nIn order to start, run it.\n";
        assert_eq!(
            filler_words(page),
            [
                "line 4: \"simply\"",
                "line 4: \"very\"",
                "line 9: \"In order to\""
            ]
        );
    }
}
