//! Group files independently of tool definitions, so an empty catalog match remains visible.
use super::{FileRow, input};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn key(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    if matches!(name, "go.mod" | "package.json") {
        return name.into();
    }
    if name == "Dockerfile" || name.starts_with("Dockerfile.") || name.ends_with(".Dockerfile") {
        return "Dockerfile".into();
    }
    match Path::new(name)
        .extension()
        .and_then(|p| p.to_str())
        .filter(|p| !p.is_empty())
    {
        Some(ext) => format!(".{ext}"),
        None => name.to_owned(),
    }
}

#[derive(Serialize)]
pub(super) struct Group<'a> {
    count: usize,
    #[serde(rename = "inScope")]
    in_scope: usize,
    example: &'a str,
    tools: BTreeSet<&'a str>,
    pub introduced: Option<bool>,
    pub review: Option<&'a str>,
}

pub(super) fn review<'a>(
    root: &Path,
    base: Option<&str>,
    rows: &'a [FileRow<'a>],
    profile: Option<&'a input::Profile>,
) -> Result<BTreeMap<String, Group<'a>>, String> {
    let in_scope = |path: &str| profile.is_none_or(|p| !super::matches(&p.review_exclude, path));
    let previous = base
        .map(|rev| -> Result<BTreeSet<String>, String> {
            let tree = input::git(root, &["ls-tree", "-rz", "--full-tree", rev])?;
            Ok(tree
                .split_terminator('\0')
                .filter_map(|entry| {
                    let (meta, path) = entry.split_once('\t')?;
                    (meta.starts_with("100") && in_scope(path)).then(|| key(path))
                })
                .collect())
        })
        .transpose()?;
    let mut groups = BTreeMap::new();
    for row in rows {
        let kind = key(row.path);
        let group = groups.entry(kind.clone()).or_insert_with(|| Group {
            count: 0,
            in_scope: 0,
            example: row.path,
            tools: BTreeSet::new(),
            introduced: previous.as_ref().map(|_| false),
            review: profile
                .and_then(|p| p.reviews.get(&kind))
                .map(String::as_str),
        });
        if in_scope(row.path) {
            if group.in_scope == 0 {
                group.example = row.path;
                group.introduced = previous.as_ref().map(|p| !p.contains(&kind));
            }
            group.in_scope += 1;
        }
        group.count += 1;
        group.tools.extend(&row.recommendations);
    }
    Ok(groups)
}
