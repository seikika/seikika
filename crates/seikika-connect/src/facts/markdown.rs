//! Relative Markdown links: how many a document has, which don't resolve to a file, and which
//! heading fragments don't exist.

use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Relative Markdown links in `text` (the document at `rel`): how many, and the targets that don't
/// resolve to a file. A target resolves as a reader would follow it: as written, or as a page
/// (`x.md`, `x.mdx`, `x/index.md`, `x/README.md`). A link starting with `/` is relative to the
/// repository root on GitHub, and to a site's content root on a docs site, which is some folder
/// above the document, possibly behind a base path (`/gh-aw/reference/auth/` for
/// `docs/src/content/docs/reference/auth.mdx`).
pub fn links_in(root: &Path, rel: &str, text: &str) -> (usize, BTreeSet<String>) {
    // A pattern rather than the parser, which sees no link inside the components of an MDX page.
    // The target is in angle brackets or has balanced parentheses, and a title can follow.
    let link = Regex::new(
        r#"\]\(\s*(?:<([^<>\n]+)>|((?:[^()\s<]|\([^()\s]*\))(?:[^()\s]|\([^()\s]*\))*))(?:\s+(?:"[^"]*"|'[^']*'|\([^()]*\)))?\s*\)"#,
    )
    .unwrap();
    let dir = Path::new(rel).parent().unwrap_or(Path::new(""));
    let (mut links, mut broken) = (0, BTreeSet::new());
    // Code is an example, not a link: drop fenced blocks and inline code first.
    let fenced = Regex::new(r"(?ms)^\s*(```|~~~).*?^\s*(```|~~~)").unwrap();
    let inline = Regex::new(r"`[^`\n]*`").unwrap();
    let prose = inline
        .replace_all(&fenced.replace_all(text, ""), "")
        .into_owned();
    let inline_targets = link.captures_iter(&prose).map(|capture| {
        capture
            .get(1)
            .or_else(|| capture.get(2))
            .expect("link regex captures its target")
            .as_str()
            .to_owned()
    });
    for destination in inline_targets.chain(reference_targets(text)) {
        let (target, fragment) = destination
            .split_once('#')
            .map_or((destination.as_str(), ""), |(path, fragment)| {
                (path, fragment)
            });
        if target.contains("://") || target.starts_with("mailto:") {
            continue;
        }
        // As written first: a file's name can contain a percent sign.
        let names_a_file = |target: &str| {
            resolves(root, dir, target)
                || percent_decoded(target).is_some_and(|name| resolves(root, dir, &name))
        };
        if !target.is_empty() && !names_a_file(target) {
            links += 1;
            broken.insert(target.to_owned());
            continue;
        }
        let anchor_result = link_anchor(root, rel, text, target, fragment);
        links += usize::from(!target.is_empty() || anchor_result.is_some());
        if anchor_result == Some(false) {
            broken.insert(destination);
        }
    }
    (links, broken)
}

/// `target` with its percent escapes read, as in `my%20page.md`, when it has any.
fn percent_decoded(target: &str) -> Option<String> {
    let mut rest = target.split('%');
    let mut bytes = rest.next()?.as_bytes().to_vec();
    let mut escaped = false;
    for part in rest {
        let (code, text) = part.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(code, 16).ok()?);
        bytes.extend_from_slice(text.as_bytes());
        escaped = true;
    }
    String::from_utf8(bytes).ok().filter(|_| escaped)
}

fn reference_targets(text: &str) -> impl Iterator<Item = String> + '_ {
    use pulldown_cmark::LinkType;

    markdown_destinations(text)
        .filter(|(link_type, _)| {
            matches!(
                link_type,
                LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
            )
        })
        .map(|(_, url)| url.into_string())
}

fn markdown_destinations(
    text: &str,
) -> impl Iterator<Item = (pulldown_cmark::LinkType, pulldown_cmark::CowStr<'_>)> + '_ {
    use pulldown_cmark::{Event, Parser, Tag};
    Parser::new(text).filter_map(|event| match event {
        Event::Start(
            Tag::Link {
                link_type,
                dest_url,
                ..
            }
            | Tag::Image {
                link_type,
                dest_url,
                ..
            },
        ) => Some((link_type, dest_url)),
        _ => None,
    })
}

/// Every local destination of a Markdown link or image in `text`, without its fragment
/// (external URLs and fragment-only links are left out).
pub fn local_markdown_paths(text: &str) -> impl Iterator<Item = String> + '_ {
    markdown_destinations(text).filter_map(|(_, url)| {
        let path = url.split_once('#').map_or(url.as_ref(), |(path, _)| path);
        let external = ["http://", "https://", "mailto:", "//"]
            .into_iter()
            .any(|prefix| path.starts_with(prefix));
        (!path.is_empty() && !external).then(|| path.to_owned())
    })
}

fn link_anchor(root: &Path, rel: &str, text: &str, target: &str, fragment: &str) -> Option<bool> {
    let dir = Path::new(rel).parent().unwrap_or(Path::new(""));
    if fragment.is_empty() || fragment.contains('%') || target.starts_with('/') {
        None
    } else if target.is_empty() && rel.ends_with(".md") {
        Some(markdown_has_anchor(text, fragment))
    } else if target.ends_with(".md") {
        root.canonicalize()
            .ok()
            .and_then(|root| {
                let path = root.join(dir).join(target).canonicalize().ok()?;
                path.starts_with(&root).then_some(path)
            })
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|target_text| markdown_has_anchor(&target_text, fragment))
    } else {
        None
    }
}

/// Match generated heading IDs in plain Markdown, including repeated headings.
fn markdown_has_anchor(text: &str, fragment: &str) -> bool {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

    let slug_chars = Regex::new(r"[^\p{L}\p{N}\p{M}_ -]").unwrap();
    let mut used = BTreeSet::new();
    let mut heading = None::<String>;
    for event in Parser::new_ext(
        text,
        Options::ENABLE_HEADING_ATTRIBUTES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS,
    ) {
        match event {
            Event::Start(Tag::Heading { id, .. }) => {
                if id.as_deref() == Some(fragment) {
                    return true;
                }
                heading = id.is_none().then(String::new);
            }
            Event::Text(value) | Event::Code(value) => {
                if let Some(title) = heading.as_mut() {
                    title.push_str(&value);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(title) = heading.take() {
                    let base = slug_chars
                        .replace_all(&title.to_lowercase(), "")
                        .replace(' ', "-");
                    let mut slug = base.clone();
                    let mut suffix = 0;
                    while !used.insert(slug.clone()) {
                        suffix += 1;
                        slug = format!("{base}-{suffix}");
                    }
                    if slug == fragment {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether `target`, linked from a document in `dir`, names a file (see [`links_in`]).
pub fn resolves(root: &Path, dir: &Path, target: &str) -> bool {
    let page = |p: PathBuf| {
        let s = p.to_string_lossy().trim_end_matches('/').to_owned();
        [
            s.clone(),
            format!("{s}.md"),
            format!("{s}.mdx"),
            format!("{s}/index.md"),
            format!("{s}/index.mdx"),
            format!("{s}/README.md"),
        ]
        .iter()
        .any(|c| Path::new(c).exists())
    };
    let Some(route) = target.strip_prefix('/') else {
        return page(root.join(dir).join(target));
    };
    let route = route.trim_end_matches('/');
    let behind_base = route.split_once('/').map_or("", |(_, rest)| rest);
    dir.ancestors().any(|above| {
        [route, behind_base]
            .iter()
            .any(|r| !r.is_empty() && page(root.join(above).join(r)))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn root_relative_links_resolve_from_the_repository_root() {
        let root = std::env::temp_dir().join(format!("seikika-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/internal")).unwrap();
        std::fs::create_dir_all(root.join("products")).unwrap();
        std::fs::write(root.join("products/README.md"), "# Products\n").unwrap();
        let text = "[a](/products/README.md) [b](../../products/README.md) [c](/missing.md) [d](https://x.dev)";
        let (links, broken) = super::links_in(&root, "docs/internal/layout.md", text);
        assert_eq!(links, 3);
        assert_eq!(broken.into_iter().collect::<Vec<_>>(), ["/missing.md"]);
        // A docs site: pages without extensions, and routes behind a base path from the content root.
        let site = root.join("site/content/docs");
        std::fs::create_dir_all(site.join("reference")).unwrap();
        std::fs::write(site.join("reference/auth.mdx"), "# Auth\n").unwrap();
        std::fs::write(site.join("reference/audit.md"), "# Audit\n").unwrap();
        let text = "[r](/app/reference/auth/) [s](./audit) [t](../reference/auth) [u](/app/reference/nope/) [v](./nope)\n`[x](run_url)`\n```\n[y](code.md)\n```\n";
        let (_, broken) = super::links_in(&root, "site/content/docs/reference/glossary.md", text);
        assert_eq!(
            broken.into_iter().collect::<Vec<_>>(),
            ["./nope", "/app/reference/nope/"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Each spelling of a link names the same file, so each gets the same answer.
    #[test]
    fn a_link_is_followed_however_it_is_spelled() {
        let root = tempfile::tempdir().unwrap();
        for name in ["there.md", "two words.md", "100%.md", "set(1).md"] {
            std::fs::write(root.path().join(name), "# Heading\n").unwrap();
        }
        let check = |text: &str| {
            let (links, broken) = super::links_in(root.path(), "README.md", text);
            (links, broken.into_iter().collect::<Vec<_>>())
        };
        for spelling in [
            "[a](NAME)",
            "[a]( NAME )",
            "[a](NAME \"A title\")",
            "[a](NAME \"A (short) title\")",
            "[a](NAME 'A title')",
            "[a](NAME (A title))",
            "[a](<NAME>)",
            "[a](<NAME> \"A title\")",
            "[a](NAME\n\"A title\")",
            "![a](NAME \"A title\")",
            "<Card>[a](NAME \"A title\")</Card>",
            "[a][b]\n\n[b]: NAME \"A title\"",
        ] {
            let there = check(&spelling.replace("NAME", "there.md"));
            assert_eq!(there, (1, vec![]), "{spelling}");
            let gone = check(&spelling.replace("NAME", "gone.md"));
            assert_eq!(gone, (1, vec!["gone.md".to_owned()]), "{spelling}");
        }
        let odd = "[a](two%20words.md) [b](<two words.md>) [c](100%.md) [d](set(1).md)";
        assert_eq!(check(odd), (4, vec![]));
        let gone = "[a](no%20words.md) [b](<no words.md>) [c](set(2).md) [d](%zz.md)";
        let (links, broken) = check(gone);
        assert_eq!(links, 4);
        assert_eq!(
            broken,
            ["%zz.md", "no words.md", "no%20words.md", "set(2).md"]
        );
        // Not links: a call in prose, and an unfinished title.
        assert_eq!(check("list[0](a b) and [a](b \"c)"), (0, vec![]));
    }

    #[test]
    fn reference_links_resolve_their_used_definitions() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("present.md"), "# Heading\n").unwrap();
        let text = concat!(
            "[valid][ok] [missing][] [shortcut] ![image][img]\n\n",
            "[ok]: present.md#heading\n",
            "[missing]: absent.md\n",
            "[shortcut]: present.md\n",
            "[img]: absent.png\n",
            "[unused]: ignored.md\n\n",
            "`[unused]`\n",
        );
        let (links, broken) = super::links_in(root.path(), "README.md", text);
        assert_eq!(links, 4);
        assert_eq!(
            broken.into_iter().collect::<Vec<_>>(),
            ["absent.md", "absent.png"]
        );
    }

    #[test]
    fn checks_heading_fragments_for_markdown_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("guide.md"),
            "## Run `jobs`\n\n## Run jobs\n",
        )
        .unwrap();
        let text = "# Local heading\n\n[local](#local-heading) [typo](#missing) [guide](guide.md#run-jobs-1) [typo](guide.md#run-job)";
        let (links, broken) = super::links_in(root.path(), "README.md", text);
        assert_eq!(links, 4);
        assert_eq!(
            broken.into_iter().collect::<Vec<_>>(),
            ["#missing", "guide.md#run-job"]
        );
    }
}
