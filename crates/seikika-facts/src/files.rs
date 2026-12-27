//! Repository metadata, Markdown links, text matches and readable pages without a portal.
use crate::measure;
mod text;
use regex::Regex;
use seikika_connect::facts::{config, repo};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Repository {
    root: PathBuf,
    code_span: Regex,
    captures: Vec<text::Capture>,
    counts: Vec<(String, Regex)>,
}
impl Repository {
    fn new(cfg: &Value) -> Result<Self, String> {
        Ok(Self {
            root: measure::root(cfg),
            code_span: Regex::new(r"`([^`\n]{1,80})`")
                .map_err(|e| format!("Markdown code span: {e}"))?,
            captures: text::Capture::from_config(cfg)?,
            counts: config::named_regexes(cfg, "counts")?,
        })
    }
}
pub(crate) fn run() -> Result<(), String> {
    let cfg = measure::options(json!({"repo":true}))?;
    let source = Repository::new(&cfg)?;
    let paths = measure::paths(&source.root, &cfg)?;
    if cfg["repo"] == true {
        let (name, data) = repo::record(&source.root, &paths);
        measure::record("repo", &format!("repo:{name}"), &data);
    }
    let base = source.root.canonicalize().ok();
    for (kind, key) in [
        ("doc", "docs"),
        ("file", "files"),
        ("document", "documents"),
    ] {
        let patterns = config::globs(&cfg, key, base.as_deref())?;
        for rel in paths.iter().filter(|p| config::matches(&patterns, p)) {
            let item = match kind {
                "doc" => source.doc_record(rel),
                "file" => source.file_record(rel),
                _ => source.document_record(rel),
            };
            if let Some(data) = item {
                measure::record(kind, &format!("{kind}:{rel}"), &data);
            }
        }
    }
    Ok(())
}
