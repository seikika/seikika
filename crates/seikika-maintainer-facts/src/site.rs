//! Public documentation pages (`site-page` records): one per Starlight content file
//! (docs/design/site-standards.md). Facts only. The manifest decides the levels.

use crate::site_text;
use regex::Regex;
pub(crate) use seikika_connect::page_review::PageReview;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

/// One content page: frontmatter, whether the sidebar reaches it, and links that do not resolve.
pub fn analyse(root: &Path, rel: &str, review: Option<&PageReview>) -> Value {
    let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let fm = parsed(frontmatter(&text));
    let title = fm_string(&fm, "title");
    let description = fm_string(&fm, "description");
    let draft = fm["draft"] == true;
    let sidebar_hidden = fm["sidebar"]["hidden"] == true || fm["hidden"] == true;
    let slug = page_slug(rel, &fm);
    let (applicable, review_hash, dependencies, missing) = review
        .filter(|_| !draft)
        .and_then(|config| config.version(root, rel))
        .map(|(hash, paths, missing)| (true, hash, paths, missing))
        .unwrap_or_default();
    json!({
        "contentHash": digest_prefix(&Sha256::digest(text.as_bytes())),
        "writingApplicable": applicable,
        "writingHash": review_hash,
        "writingInputs": dependencies,
        "writingMissingEvidence": missing,
        "path": rel,
        "slug": slug,
        "title": title,
        "duplicateTitle": !title.is_empty() && title_elsewhere(root, rel, &title),
        "descriptionChars": description.chars().count(),
        "descriptionAlnum": description.chars().any(char::is_alphanumeric),
        "draft": draft,
        "sidebarHidden": sidebar_hidden,
        "inSidebar": in_sidebar(root, rel, &slug, draft, sidebar_hidden),
        "missingFiles": missing_links(root, rel, &text),
        "secretHits": secrets(rel, &text),
        "staleReleases": site_text::stale_releases(&text, root),
        "longCommandLines": site_text::long_command_lines(&text),
        "fillerWords": site_text::filler_words(&text),
    })
}

fn digest_prefix(bytes: &[u8]) -> String {
    bytes.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// The directory builds its entries from public connector landing pages.
pub(crate) fn connector_guide(root: &Path, site: &str, package: &str) -> Option<String> {
    let name = package.strip_prefix("seikika-connector-")?;
    let route = public_guide(root, site, "connectors", name)?;
    for page in ["reference", "example"] {
        let slug = format!("connectors/{name}/{page}");
        if !is_published_page(root, &format!("{site}/src/content/docs/{slug}.md"), &slug) {
            return None;
        }
    }
    Some(route)
}

fn overview_prose(page: &str) -> bool {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut in_paragraph = false;
    let mut labels = 0;
    Parser::new(page).any(|e| {
        match e {
            Event::Start(Tag::Paragraph) => in_paragraph = true,
            Event::End(TagEnd::Paragraph) => in_paragraph = false,
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => labels += 1,
            Event::End(TagEnd::Link | TagEnd::Image) => labels -= 1,
            Event::Text(t) if in_paragraph && labels == 0 && !t.starts_with("import ") => {
                return t
                    .split_whitespace()
                    .filter(|w| w.chars().any(char::is_alphabetic))
                    .count()
                    >= 2;
            }
            _ => {}
        }
        false
    })
}

fn fixture_command(page: &str, name: &str) -> bool {
    use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
    let command = format!("seikika report packages/{name}/tests --fixtures");
    let html = format!("{command} -o html --out report.html");
    Parser::new(page).into_offset_iter().any(|(event, range)| {
        let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang))) = event else {
            return false;
        };
        let mut lines = page[range.clone()].lines();
        let Some(fence) = lines
            .next()
            .and_then(|l| l.trim().strip_suffix(lang.as_ref()))
        else {
            return false;
        };
        matches!(lang.as_ref(), "sh" | "bash" | "shell")
            && lines.next_back().is_some_and(|l| l.trim() == fence)
            && lines.any(|l| l.trim() == command || l.trim() == html)
            && overview_prose(&page[range.end..])
    })
}

/// Return the missing parts of the published package walkthrough. A reviewer
/// still needs to judge whether the procedure leads to the promised result.
pub(crate) fn guide_gaps(root: &Path, site: &str, name: &str) -> Vec<&'static str> {
    let base = format!("{site}/src/content/docs/packages/{name}");
    let body = |suffix: &str, page: &str| {
        let rel = format!("{base}{suffix}");
        if !is_published_page(root, &rel, &format!("packages/{name}{page}")) {
            return String::new();
        }
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        text.lines()
            .skip(1)
            .skip_while(|l| *l != "---")
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut gaps = Vec::new();
    if ![".md", ".mdx", "/index.md", "/index.mdx"]
        .iter()
        .any(|ext| overview_prose(&body(ext, "")))
    {
        gaps.push("overview prose");
    }
    let component = format!(r#"<PackageParameters slug="{name}" />"#);
    let reference = body("/reference.mdx", "/reference");
    if !pulldown_cmark::Parser::new(&reference)
        .into_offset_iter()
        .any(|(e, range)| {
            matches!(
                e,
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::HtmlBlock)
            ) && reference[range].trim() == component
        })
    {
        gaps.push("parameter reference for this package");
    }
    if !fixture_command(&body("/example.md", "/example"), name) {
        gaps.push("worked example with a fixture report");
    }
    gaps
}

pub(crate) fn public_guide(root: &Path, site: &str, section: &str, name: &str) -> Option<String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return None;
    }
    let slug = format!("{section}/{name}");
    let docs = format!("{site}/src/content/docs");
    if !is_published_page(root, &format!("{docs}/{section}/index.mdx"), section) {
        return None;
    }
    [
        format!("{slug}.md"),
        format!("{slug}.mdx"),
        format!("{slug}/index.md"),
        format!("{slug}/index.mdx"),
    ]
    .iter()
    .any(|page| is_published_page(root, &format!("{docs}/{page}"), &slug))
    .then(|| format!("/{slug}/"))
}

fn is_published_page(root: &Path, rel: &str, slug: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join(rel)) else {
        return false;
    };
    let fm = parsed(frontmatter(&text));
    if fm_string(&fm, "title").is_empty() || fm_string(&fm, "description").is_empty() {
        return false;
    }
    let slug_override = fm_string(&fm, "slug");
    let hidden = fm["sidebar"]["hidden"] == true || fm["hidden"] == true;
    (slug_override.is_empty() || slug_override == slug)
        && in_sidebar(root, rel, slug, fm["draft"] == true, hidden)
}

fn frontmatter(text: &str) -> &str {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"));
    let Some(rest) = rest else {
        return "";
    };
    rest.find("\n---").map(|i| &rest[..i]).unwrap_or("")
}

/// The frontmatter as YAML (Starlight reads it that way), or null when it doesn't parse.
fn parsed(fm: &str) -> Value {
    serde_norway::from_str(fm).unwrap_or(Value::Null)
}

/// A top-level string key, trimmed: a nested `hero: {title: …}` or a blank `title: " "` is no
/// title.
fn fm_string(fm: &Value, key: &str) -> String {
    fm[key]
        .as_str()
        .map(|t| t.trim().to_owned())
        .unwrap_or_default()
}

/// Whether another content page has the same title (a reader can't tell them apart in search or
/// the sidebar).
fn title_elsewhere(root: &Path, rel: &str, title: &str) -> bool {
    let Some(site) = site_dir(rel) else {
        return false;
    };
    let dir = root.join(site).join("src/content/docs");
    walkdir::WalkDir::new(&dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            matches!(
                e.path().extension().and_then(|x| x.to_str()),
                Some("md" | "mdx")
            )
        })
        .filter(|e| !e.path().ends_with(rel) && root.join(rel) != e.path())
        .any(|e| {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            fm_string(&parsed(frontmatter(&text)), "title").eq_ignore_ascii_case(title)
        })
}

/// Slug under `src/content/docs`. The root `index` page is empty, which Starlight serves at `/`.
fn slug(rel: &str) -> String {
    let rest = rel
        .split_once("/src/content/docs/")
        .map(|(_, r)| r)
        .unwrap_or(rel);
    let no_ext = rest.trim_end_matches(".mdx").trim_end_matches(".md");
    if no_ext == "index" {
        String::new()
    } else if let Some(dir) = no_ext.strip_suffix("/index") {
        dir.to_string()
    } else {
        no_ext.to_string()
    }
}

/// The address Starlight gives a page: its `slug:` when it sets one, else its path.
fn page_slug(rel: &str, fm: &Value) -> String {
    let own = fm_string(fm, "slug");
    match own.trim_matches('/') {
        "" => slug(rel),
        own => own.to_owned(),
    }
}

/// Whether a content page is served at `target`. A draft is left out of the published site, and
/// a page with its own `slug:` is no longer at the address of its file.
fn content_page(root: &Path, site: &str, target: &str) -> bool {
    let base = format!("{site}/src/content/docs");
    let served = |rel: &str| {
        std::fs::read_to_string(root.join(rel)).is_ok_and(|text| {
            let fm = parsed(frontmatter(&text));
            fm["draft"] != true && page_slug(rel, &fm) == target
        })
    };
    let files = if target.is_empty() {
        vec!["index".to_owned()]
    } else {
        vec![target.to_owned(), format!("{target}/index")]
    };
    files
        .iter()
        .flat_map(|file| ["md", "mdx"].map(|ext| format!("{base}/{file}.{ext}")))
        .any(|rel| served(&rel))
        || walkdir::WalkDir::new(root.join(&base))
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .filter_map(|e| Some(e.path().strip_prefix(root).ok()?.to_str()?.to_owned()))
            .filter(|rel| rel.ends_with(".md") || rel.ends_with(".mdx"))
            .any(|rel| served(&rel))
}

fn read_config(root: &Path, dir: &str) -> String {
    ["astro.config.mjs", "astro.config.ts", "astro.config.js"]
        .iter()
        .map(|name| root.join(dir).join(name))
        .find(|p| p.is_file())
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

/// `base: '/seikika'` → `seikika`. Empty when the site is served at the domain root.
fn site_base(config: &str) -> String {
    compile(r#"base\s*:\s*['"]([^'"]+)['"]"#)
        .captures(config)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim_matches('/').to_string())
        .unwrap_or_default()
}

fn site_dir(rel: &str) -> Option<&str> {
    rel.split_once("/src/content/docs/").map(|(dir, _)| dir)
}

fn in_sidebar(root: &Path, rel: &str, slug: &str, draft: bool, hidden: bool) -> bool {
    if draft || hidden {
        return false;
    }
    if slug.is_empty() {
        return true;
    }
    let Some(dir) = site_dir(rel) else {
        return false;
    };
    let config = read_config(root, dir)
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let dirs = compile(r#"directory\s*:\s*['"]([^'"]+)['"]"#);
    if dirs.captures_iter(&config).any(|c| {
        let dir = c.get(1).map(|m| m.as_str()).unwrap_or("");
        slug == dir || slug.starts_with(&format!("{dir}/"))
    }) {
        return true;
    }
    config.contains(&format!("'{slug}'")) || config.contains(&format!("\"{slug}\""))
}

fn missing_links(root: &Path, rel: &str, text: &str) -> Vec<String> {
    let mut missing = Vec::new();
    for target in seikika_connect::facts::markdown::local_markdown_paths(text) {
        let ok = if target.starts_with('/') {
            site_link_exists(root, rel, &target)
        } else {
            file_exists(root, rel, &target)
        };
        if !ok {
            missing.push(target);
        }
    }
    missing.sort();
    missing.dedup();
    missing
}

/// A Starlight root-relative link names a content page. When `astro.config` sets `base`, the
/// link has to include it: GitHub Pages serves the site under that prefix, and Starlight does
/// not rewrite a markdown link that already starts with `/`.
fn site_link_exists(root: &Path, rel: &str, target: &str) -> bool {
    let Some(dir) = site_dir(rel) else {
        return false;
    };
    let config = read_config(root, dir);
    let prefix = site_base(&config);
    let mut slug = target.trim_matches('/').to_string();
    if !prefix.is_empty() {
        if slug == prefix {
            slug.clear();
        } else if let Some(rest) = slug.strip_prefix(&format!("{prefix}/")) {
            slug = rest.to_string();
        } else {
            return false;
        }
    }
    public_file(root, dir, &slug)
        || astro_page(root, dir, &slug)
        || generated_page(root, dir, &slug)
        || content_page(root, dir, &slug)
}

/// A file shipped next to the site (`public/report/index.html` → `/report/`).
fn public_file(root: &Path, site: &str, slug: &str) -> bool {
    if slug.is_empty() {
        return false;
    }
    let public = root.join(site).join("public");
    public.join(format!("{slug}.html")).is_file()
        || public.join(slug).join("index.html").is_file()
        || public.join(slug).is_file()
}

/// An Astro page under `src/pages` (`report-hosted` → `src/pages/report-hosted.astro`).
fn astro_page(root: &Path, site: &str, slug: &str) -> bool {
    if slug.is_empty() {
        return false;
    }
    let pages = root.join(site).join("src/pages");
    pages.join(format!("{slug}.astro")).is_file() || pages.join(slug).join("index.astro").is_file()
}

/// Routes supplied by site integrations and the build rather than by files in src/pages.
fn generated_page(root: &Path, site: &str, slug: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join(site).join("src/data/site-routes.json"))
    else {
        return false;
    };
    let Ok(routes) = serde_json::from_str::<std::collections::BTreeMap<String, String>>(&text)
    else {
        return false;
    };
    routes
        .values()
        .any(|path| path.starts_with('/') && path.trim_matches('/') == slug)
}

fn file_exists(root: &Path, rel: &str, target: &str) -> bool {
    let from = root.join(rel);
    let Some(parent) = from.parent() else {
        return false;
    };
    let path = parent.join(target);
    path.is_file() || path.is_dir()
}

fn secrets(rel: &str, text: &str) -> Vec<String> {
    seikika_connect::facts::hygiene::secrets(rel, text)
}

fn compile(pat: &str) -> Regex {
    Regex::new(pat).unwrap_or_else(|_| panic!("static regex {pat}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn writing_version_tracks_only_the_page_and_declared_evidence() {
        use std::fs;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(
            root.join("scope.json"),
            r#"{"guide":"guide","pages":{"page":["receipt"]}}"#,
        )
        .unwrap();
        let review = super::PageReview::load(root, "scope.json").unwrap();
        fs::write(root.join("page"), "page body").unwrap();
        fs::write(root.join("guide"), "guide text").unwrap();
        assert!(review.version(root, "another").is_none());
        assert_eq!(review.version(root, "page").unwrap().2, ["receipt"]);
        fs::write(root.join("receipt"), "ran command").unwrap();
        let hash = || review.version(root, "page").unwrap().0.unwrap();
        let original = hash();
        assert_eq!(original.len(), 12);
        fs::write(root.join("another"), "unrelated").unwrap();
        assert_eq!(hash(), original);
        for name in ["page", "guide", "receipt"] {
            let before = hash();
            fs::write(root.join(name), "updated").unwrap();
            assert_ne!(hash(), before);
        }
        fs::write(root.join("receipt"), "").unwrap();
        assert!(review.version(root, "page").unwrap().0.is_none());
        fs::write(
            root.join("scope.json"),
            r#"{"guide":"guide","pages":{"page":["../outside"]}}"#,
        )
        .unwrap();
        assert!(super::PageReview::load(root, "scope.json").is_err());
    }

    #[test]
    fn only_a_top_level_non_blank_title_counts() {
        let title = |fm: &str| super::fm_string(&super::parsed(fm), "title");
        assert_eq!(title("hero:\n  title: Nested\n"), "");
        assert_eq!(title("title: \"  \"\n"), "");
        assert_eq!(title("title: >-\n  Folded\n  title\n"), "Folded title");
        assert_eq!(title("title: DX Benchmarks\n"), "DX Benchmarks");
    }

    use super::*;
    use serde_json::json;

    struct Tmp(std::path::PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str, files: &[(&str, &str)]) -> Tmp {
        let root = std::env::temp_dir().join(format!("seikika-site-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (rel, body) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
        Tmp(root)
    }

    #[test]
    fn a_package_needs_prose_its_own_parameters_and_a_fixture_replay() {
        let header = "---\ntitle: Files\ndescription: File sizes.\n---\n";
        let overview = "npm/site/src/content/docs/packages/files.md";
        let example = "npm/site/src/content/docs/packages/files/example.md";
        let reference = "npm/site/src/content/docs/packages/files/reference.mdx";
        let tmp = scratch(
            "package-guide",
            &[
                (
                    "npm/site/astro.config.mjs",
                    "sidebar: [{ autogenerate: { directory: 'packages' } }]",
                ),
                (overview, header),
                (example, header),
                (reference, header),
            ],
        );
        let gaps = || guide_gaps(&tmp.0, "npm/site", "files");
        assert_eq!(gaps().len(), 3);
        std::fs::write(
            tmp.0.join(overview),
            format!("{header}Install the scanner."),
        )
        .unwrap();
        for name in ["other", "files"] {
            std::fs::write(
                tmp.0.join(reference),
                format!("{header}<PackageParameters slug=\"{name}\" />"),
            )
            .unwrap();
            std::fs::write(
                tmp.0.join(example),
                format!("{header}```sh\nseikika report packages/{name}/tests --fixtures\n```\nOpen the report."),
            )
            .unwrap();
            assert_eq!(gaps().len(), if name == "files" { 0 } else { 2 });
        }
        std::fs::write(
            tmp.0.join(overview),
            format!("{header}## Setup\n<!-- placeholder -->"),
        )
        .unwrap();
        assert_eq!(gaps(), ["overview prose"]);
        let hidden = "<!--\nInstall the scanner.\n-->\n```\nInstall the scanner.\n```";
        assert!(!overview_prose(hidden));
        let command = "seikika report packages/files/tests --fixtures";
        let footer = "![A screenshot](example.png)\n\n[Package overview](/packages/files/)";
        assert!(!fixture_command(
            &format!("```sh\n{command}\n```\n{footer}"),
            "files"
        ));
        assert!(!fixture_command(&format!("```sh\n{command}"), "files"));
        assert!(!fixture_command(&format!("```sh\n{command}\n```"), "files"));
        assert!(!fixture_command(
            &format!("```text\n{command}\n```"),
            "files"
        ));
        let tag = "<PackageParameters slug=\"files\" />";
        std::fs::write(
            tmp.0.join(reference),
            format!("{header}<!--\n{tag}\n-->\n```\n{tag}\n```"),
        )
        .unwrap();
        assert_eq!(gaps().len(), 2);
    }

    #[test]
    fn a_public_connector_guide_requires_no_manual_directory_link() {
        let config = "npm/site/astro.config.mjs";
        let directory = "npm/site/src/content/docs/connectors/index.mdx";
        let guide = "npm/site/src/content/docs/connectors/github.md";
        let header = "---\ntitle: Connector\ndescription: What it reads.\n---\n";
        let tmp = scratch(
            "connector-guide",
            &[
                (
                    config,
                    "sidebar: [{ autogenerate: { directory: 'connectors' } }]",
                ),
                (directory, header),
                (guide, header),
            ],
        );
        let route = || connector_guide(&tmp.0, "npm/site", "seikika-connector-github");
        assert_eq!(route(), None);
        let sub = tmp.0.join("npm/site/src/content/docs/connectors/github");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("reference.md"), header).unwrap();
        assert_eq!(route(), None);
        std::fs::write(sub.join("example.md"), header).unwrap();
        assert_eq!(route().as_deref(), Some("/connectors/github/"));
        for change in [
            "draft: true",
            "sidebar: {hidden: true}",
            "slug: another-url",
        ] {
            std::fs::write(
                tmp.0.join(guide),
                header.replace("\n---", &format!("\n{change}\n---")),
            )
            .unwrap();
            assert_eq!(route(), None, "{change}");
        }
        std::fs::remove_file(tmp.0.join(guide)).unwrap();
        assert_eq!(route(), None, "the connector needs its own landing page");
        std::fs::write(tmp.0.join(guide), header).unwrap();
        std::fs::write(tmp.0.join(config), "sidebar: ['connectors']").unwrap();
        assert_eq!(route(), None, "sidebar only lists the directory");
    }

    #[test]
    fn a_link_follows_the_address_a_page_is_served_at() {
        let docs = "npm/site/src/content/docs";
        let root = scratch(
            "served-address",
            &[
                (&format!("{docs}/moved.md"), "---\nslug: guides/new\n---\n"),
                (&format!("{docs}/unfinished.md"), "---\ndraft: true\n---\n"),
                (
                    &format!("{docs}/plain/index.md"),
                    "---\ntitle: Plain\n---\n",
                ),
            ],
        );
        let from = format!("{docs}/other.md");
        let exists = |target: &str| site_link_exists(&root.0, &from, target);
        assert!(exists("/guides/new/"));
        assert!(!exists("/moved/"), "the file's own address is gone");
        assert!(!exists("/unfinished/"), "a draft is not published");
        assert!(exists("/plain/"));
        assert!(!exists("/"));
        let page = analyse(&root.0, &format!("{docs}/moved.md"), None);
        assert_eq!(page["slug"], "guides/new");
    }

    #[test]
    fn a_generated_page_resolves_under_the_project_base() {
        let root = scratch(
            "generated-page",
            &[
                (
                    "npm/site/astro.config.mjs",
                    "export default { base: '/seikika' };",
                ),
                (
                    "npm/site/src/data/site-routes.json",
                    r#"{"report":"/report","storybook":"/storybook"}"#,
                ),
            ],
        );
        let from = "npm/site/src/content/docs/index.md";
        assert!(site_link_exists(&root.0, from, "/seikika/report/"));
        assert!(site_link_exists(&root.0, from, "/seikika/storybook/"));
        assert!(!site_link_exists(&root.0, from, "/report/"));
        assert!(!site_link_exists(&root.0, from, "/seikika/missing/"));
    }

    #[test]
    fn a_sidebar_page_with_resolving_links_is_complete() {
        let tmp = scratch(
            "good",
            &[
                (
                    "npm/site/astro.config.mjs",
                    "sidebar: [{ autogenerate: { directory: 'concepts' } }]",
                ),
                (
                    "npm/site/src/content/docs/concepts/scorecards.md",
                    "---\ntitle: Scorecards\ndescription: Levels and evidence.\n---\nSee [the catalog](/concepts/catalog/).\n",
                ),
                (
                    "npm/site/src/content/docs/concepts/catalog.md",
                    "---\ntitle: Catalog\ndescription: Entities.\n---\n",
                ),
            ],
        );
        let page = analyse(
            &tmp.0,
            "npm/site/src/content/docs/concepts/scorecards.md",
            None,
        );
        assert_eq!(page["slug"], "concepts/scorecards");
        assert_eq!(page["title"], "Scorecards");
        assert_eq!(page["descriptionChars"], 20);
        assert_eq!(page["descriptionAlnum"], true);
        assert_eq!(page["inSidebar"], true);
        assert_eq!(page["missingFiles"], json!([]));
        assert_eq!(page["secretHits"], json!([]));
    }

    #[test]
    fn a_punctuation_only_description_has_no_letter_or_number() {
        let tmp = scratch(
            "punct",
            &[(
                "npm/site/src/content/docs/punct.md",
                "---\ntitle: Punctuation only\ndescription: \"--- ... --- ... --- ...\"\n---\nBody.\n",
            )],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/punct.md", None);
        assert!(page["descriptionChars"].as_i64().unwrap() >= 20);
        assert_eq!(page["descriptionAlnum"], false);
    }

    #[test]
    fn reference_and_titled_links_use_the_served_base() {
        let home = r#"---
title: Home
---
[Run][run] [Missing](/seikika/missing/ "Title")

[run]: /seikika/start/run/

```md
[Code example](/seikika/example-only/)
```
"#;
        let tmp = scratch(
            "markdown-link-forms",
            &[
                ("npm/site/astro.config.mjs", "base: '/seikika',"),
                ("npm/site/src/content/docs/index.md", home),
                ("npm/site/src/content/docs/start/run.md", "# Run"),
            ],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/index.md", None);
        assert_eq!(page["missingFiles"], json!(["/seikika/missing/"]));
    }

    #[test]
    fn a_root_relative_link_must_include_the_pages_base() {
        let tmp = scratch(
            "base",
            &[
                ("npm/site/astro.config.mjs", "base: '/seikika',"),
                (
                    "npm/site/src/content/docs/index.md",
                    "---\ntitle: Home\ndescription: Home.\n---\n[Run](/start/run/) [ok](/seikika/start/run/)\n",
                ),
                (
                    "npm/site/src/content/docs/start/run.md",
                    "---\ntitle: Run\ndescription: Run.\n---\n",
                ),
            ],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/index.md", None);
        assert_eq!(page["missingFiles"], json!(["/start/run/"]));
    }

    #[test]
    fn a_link_to_a_published_file_resolves() {
        let tmp = scratch(
            "public",
            &[
                ("npm/site/astro.config.mjs", "base: '/seikika',"),
                ("npm/site/public/report/index.html", "<h1>report</h1>"),
                (
                    "npm/site/src/content/docs/demo/report.md",
                    "---\ntitle: Report\ndescription: The report.\n---\n[Open it](/seikika/report/)\n",
                ),
            ],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/demo/report.md", None);
        assert_eq!(page["missingFiles"], json!([]));
        assert_eq!(page["inSidebar"], false);
    }

    #[test]
    fn a_link_to_an_astro_page_resolves() {
        let tmp = scratch(
            "astro",
            &[
                ("npm/site/astro.config.mjs", "base: '/seikika',"),
                (
                    "npm/site/src/pages/report-hosted.astro",
                    "<seikika-report></seikika-report>\n",
                ),
                (
                    "npm/site/src/content/docs/demo/report.md",
                    "---\ntitle: Report\ndescription: The report.\n---\n[Hosted](/seikika/report-hosted/)\n",
                ),
            ],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/demo/report.md", None);
        assert_eq!(page["missingFiles"], json!([]));
    }

    #[test]
    fn a_draft_is_not_in_the_sidebar() {
        let tmp = scratch(
            "draft",
            &[(
                "npm/site/src/content/docs/draft.md",
                "---\ntitle: Later\ndescription: Not published.\ndraft: true\n---\n",
            )],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/draft.md", None);
        assert_eq!(page["draft"], true);
        assert_eq!(page["inSidebar"], false);
    }

    #[test]
    fn commented_sidebar_entries_do_not_make_pages_reachable() {
        let tmp = scratch(
            "commented-sidebar",
            &[
                (
                    "npm/site/astro.config.mjs",
                    "sidebar: [\n  // { autogenerate: { directory: 'concepts' } },\n  // { slug: 'concepts/catalog' },\n]\n",
                ),
                (
                    "npm/site/src/content/docs/concepts/catalog.md",
                    "---\ntitle: Catalog\n---\n",
                ),
            ],
        );
        let page = analyse(
            &tmp.0,
            "npm/site/src/content/docs/concepts/catalog.md",
            None,
        );
        assert_eq!(page["inSidebar"], false);
    }

    #[test]
    fn a_draft_with_the_same_title_is_reported_as_a_duplicate() {
        let published = "npm/site/src/content/docs/catalog.md";
        let draft = "npm/site/src/content/docs/draft.mdx";
        let tmp = scratch(
            "duplicate-title",
            &[
                (published, "---\ntitle: Catalog\n---\n"),
                (draft, "---\ntitle: catalog\ndraft: true\n---\n"),
            ],
        );
        assert_eq!(analyse(&tmp.0, published, None)["duplicateTitle"], true);
        assert_eq!(analyse(&tmp.0, draft, None)["duplicateTitle"], true);
    }

    #[test]
    fn a_broken_link_and_a_secret_are_facts() {
        let token = format!("ghp_{}", "a".repeat(36));
        let tmp = scratch(
            "bad",
            &[(
                "npm/site/src/content/docs/unsafe.md",
                &format!("---\n---\nSee [gone](/missing/).\n{token}\n"),
            )],
        );
        let page = analyse(&tmp.0, "npm/site/src/content/docs/unsafe.md", None);
        assert_eq!(page["title"], "");
        assert_eq!(page["missingFiles"], json!(["/missing/"]));
        assert_eq!(
            page["secretHits"][0],
            "npm/site/src/content/docs/unsafe.md:4 github-token"
        );
    }
}
