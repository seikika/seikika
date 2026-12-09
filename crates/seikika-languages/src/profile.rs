//! The operator's policy for a file once its language is known: which exclusion takes it out,
//! which dialects it falls in, which tools check it and which standards apply.

use regex::Regex;
use seikika_connect::files::glob;
use seikika_model::languages::{Dialect, Exclusion, Languages, Profile, Standards, ToolUse};
use serde::Serialize;

/// A tool that checks the file, and why.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Check {
    pub tool: String,
    pub role: String,
    pub mode: String,
    /// `language`, `dialect <name>` or `every file`.
    pub via: String,
    /// `now` for a `file` tool, which preflight can run on the file alone; `last run` for a
    /// `unit` or `repository` tool, whose facts come from the last full run.
    pub measured: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// A scorecard the profile says applies, and through what.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Standard {
    pub scorecard: String,
    /// `language`, `dialect <name>` or `unit`.
    pub via: String,
}

/// The exclusion that takes a file out of every profile.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Excluded {
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// The `languages` section with its globs compiled once.
pub struct Policy {
    pub cfg: Languages,
    exclude: Vec<(Vec<Regex>, Vec<Regex>)>,
    every_file_skip: Vec<Vec<Regex>>,
    dialects: Vec<(String, String, Vec<Regex>)>,
    registry_paths: Vec<(String, Vec<Regex>)>,
}

fn compile(list: &[String], what: &str) -> Result<Vec<Regex>, String> {
    list.iter()
        .map(|g| glob(g).map_err(|e| format!("languages: {what}: {e}")))
        .collect()
}

impl Policy {
    /// Compile `cfg`'s globs. An invalid glob is an error that names where it is.
    pub fn new(cfg: Languages) -> Result<Self, String> {
        let exclude = cfg
            .exclude
            .iter()
            .enumerate()
            .map(|(i, e)| {
                Ok((
                    compile(&e.paths, &format!("exclude[{i}].paths"))?,
                    compile(&e.except, &format!("exclude[{i}].except"))?,
                ))
            })
            .collect::<Result<_, String>>()?;
        let every_file_skip = cfg
            .every_file
            .iter()
            .map(|t| compile(&t.skip, &format!("everyFile {} skip", t.tool)))
            .collect::<Result<_, String>>()?;
        let mut dialects = Vec::new();
        for (lang, p) in &cfg.profiles {
            for (name, d) in &p.dialects {
                let at = format!("profiles.{lang}.dialects.{name}.paths");
                dialects.push((lang.clone(), name.clone(), compile(&d.paths, &at)?));
            }
        }
        let registry_paths = cfg
            .registry
            .iter()
            .filter(|(_, r)| !r.paths.is_empty())
            .map(|(name, r)| {
                Ok((
                    name.clone(),
                    compile(&r.paths, &format!("registry.{name}.paths"))?,
                ))
            })
            .collect::<Result<_, String>>()?;
        Ok(Policy {
            cfg,
            exclude,
            every_file_skip,
            dialects,
            registry_paths,
        })
    }

    /// The language a registry entry's `paths` assigns to `path`, if any.
    pub fn assigned(&self, path: &str) -> Option<&str> {
        self.registry_paths
            .iter()
            .find(|(_, res)| res.iter().any(|re| re.is_match(path)))
            .map(|(name, _)| name.as_str())
    }

    /// The first exclusion whose paths match `path` and whose `except` doesn't.
    pub fn excluded(&self, path: &str) -> Option<Excluded> {
        self.exclude
            .iter()
            .zip(&self.cfg.exclude)
            .find(|((paths, except), _)| {
                paths.iter().any(|re| re.is_match(path))
                    && !except.iter().any(|re| re.is_match(path))
            })
            .map(|(_, e): (_, &Exclusion)| Excluded {
                reason: e.reason.clone(),
                source: e.source.clone(),
            })
    }

    /// The profile of `language`, if the portal has one.
    pub fn profile(&self, language: &str) -> Option<&Profile> {
        self.cfg.profiles.get(language)
    }

    /// The names of `language`'s dialects that match `path`, in name order.
    pub fn dialects(&self, language: &str, path: &str) -> Vec<(&str, &Dialect)> {
        let Some(p) = self.profile(language) else {
            return Vec::new();
        };
        self.dialects
            .iter()
            .filter(|(l, _, res)| l == language && res.iter().any(|re| re.is_match(path)))
            .filter_map(|(_, name, _)| p.dialects.get_key_value(name))
            .map(|(n, d)| (n.as_str(), d))
            .collect()
    }

    /// The `everyFile` tools that run on `path`: those whose `skip` matches neither the whole path
    /// nor any one of its segments, as codespell's `skip` does.
    pub fn every_file(&self, path: &str) -> Vec<&ToolUse> {
        self.cfg
            .every_file
            .iter()
            .zip(&self.every_file_skip)
            .filter(|(_, skip)| {
                !skip
                    .iter()
                    .any(|re| re.is_match(path) || path.split('/').any(|seg| re.is_match(seg)))
            })
            .map(|(t, _)| t)
            .collect()
    }
}

/// The checks on a file: its language's tools, each matching dialect's, then `everyFile`'s.
pub fn checks(
    profile: Option<&Profile>,
    dialects: &[(&str, &Dialect)],
    every: &[&ToolUse],
) -> Vec<Check> {
    let check = |t: &ToolUse, via: String| Check {
        tool: t.tool.clone(),
        role: t.role.clone(),
        mode: t.mode.clone(),
        via,
        measured: if t.mode == "file" { "now" } else { "last run" },
        command: t.command.clone(),
    };
    let mut out: Vec<Check> = Vec::new();
    for t in profile.map(|p| p.tools.as_slice()).unwrap_or_default() {
        out.push(check(t, "language".into()));
    }
    for (name, d) in dialects {
        for t in &d.tools {
            out.push(check(t, format!("dialect {name}")));
        }
    }
    for t in every {
        if !out.iter().any(|c| c.tool == t.tool) {
            out.push(check(t, "every file".into()));
        }
    }
    out
}

/// The standards the profile names for a file, deduplicated, language first.
pub fn standards(profile: Option<&Profile>, dialects: &[(&str, &Dialect)]) -> Vec<Standard> {
    let mut out: Vec<Standard> = Vec::new();
    let mut add = |s: &Standards, via: &str| {
        for card in &s.via_language {
            if !out.iter().any(|x| &x.scorecard == card) {
                out.push(Standard {
                    scorecard: card.clone(),
                    via: via.to_owned(),
                });
            }
        }
        for card in &s.via_unit {
            if !out.iter().any(|x| &x.scorecard == card) {
                out.push(Standard {
                    scorecard: card.clone(),
                    via: "unit".to_owned(),
                });
            }
        }
    };
    if let Some(p) = profile {
        add(&p.standards, "language");
    }
    for (name, d) in dialects {
        add(&d.standards, &format!("dialect {name}"));
    }
    out
}

/// The review checklists for a file: each matching dialect's, then the language's.
pub fn checklists(profile: Option<&Profile>, dialects: &[(&str, &Dialect)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let reviews = dialects
        .iter()
        .filter_map(|(_, d)| d.review.as_ref())
        .chain(profile.and_then(|p| p.review.as_ref()));
    for r in reviews {
        for c in &r.checklists {
            if !out.contains(c) {
                out.push(c.clone());
            }
        }
    }
    out
}

/// The agent skill for a file: the first matching dialect's, else the language's.
pub fn skill(profile: Option<&Profile>, dialects: &[(&str, &Dialect)]) -> Option<String> {
    dialects
        .iter()
        .find_map(|(_, d)| d.skill.clone())
        .or_else(|| profile.and_then(|p| p.skill.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(yaml: &str) -> Policy {
        Policy::new(serde_norway::from_str(yaml).unwrap()).unwrap()
    }

    #[test]
    fn exclusions_honour_except() {
        let p =
            policy("exclude: [{paths: [vendor/**], except: ['**/*.bazel'], reason: third-party}]");
        assert_eq!(p.excluded("vendor/a/lib.rs").unwrap().reason, "third-party");
        assert!(p.excluded("vendor/a/BUILD.bazel").is_none());
        assert!(p.excluded("src/lib.rs").is_none());
    }

    #[test]
    fn every_dialect_that_matches_applies() {
        let p = policy(
            r#"
profiles:
  YAML:
    tools: [{tool: yamark, role: formatter, mode: file}]
    standards: {viaLanguage: [yaml-card]}
    dialects:
      workflow:
        paths: [.github/workflows/*.yml]
        tools: [{tool: actionlint, role: linter, mode: file}, {tool: zizmor, role: security, mode: repository}]
        standards: {viaLanguage: [ci-card]}
        review: {checklists: [ci.md]}
        skill: edit-ci
      anything-in-github:
        paths: [.github/**]
        standards: {viaUnit: [repo-card], viaLanguage: [yaml-card]}
everyFile:
  - {tool: codespell, role: spelling, mode: file, skip: [fixtures, '*.lock']}
  - {tool: yamark, role: formatter, mode: file}
"#,
        );
        let path = ".github/workflows/ci.yml";
        let d = p.dialects("YAML", path);
        assert_eq!(
            d.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            ["anything-in-github", "workflow"]
        );
        let prof = p.profile("YAML");
        let c = checks(prof, &d, &p.every_file(path));
        let names: Vec<_> = c
            .iter()
            .map(|c| (c.tool.as_str(), c.via.as_str(), c.measured))
            .collect();
        assert_eq!(
            names,
            [
                ("yamark", "language", "now"),
                ("actionlint", "dialect workflow", "now"),
                ("zizmor", "dialect workflow", "last run"),
                ("codespell", "every file", "now"),
            ]
        );
        let s = standards(prof, &d);
        assert_eq!(
            s.iter()
                .map(|s| (s.scorecard.as_str(), s.via.as_str()))
                .collect::<Vec<_>>(),
            [
                ("yaml-card", "language"),
                ("repo-card", "unit"),
                ("ci-card", "dialect workflow")
            ]
        );
        assert_eq!(checklists(prof, &d), ["ci.md"]);
        assert_eq!(skill(prof, &d).as_deref(), Some("edit-ci"));
        assert!(p.dialects("YAML", "config.yml").is_empty());
        assert!(p.dialects("JSON", path).is_empty());
    }

    #[test]
    fn every_file_skip_matches_a_whole_path_or_a_segment() {
        let p = policy(
            "everyFile: [{tool: codespell, role: spelling, mode: file, skip: [fixtures, '*.lock', docs/old/**]}]",
        );
        assert_eq!(p.every_file("src/a.rs").len(), 1);
        assert!(p.every_file("tests/fixtures/a.txt").is_empty());
        assert!(p.every_file("Cargo.lock").is_empty());
        assert!(p.every_file("docs/old/x.md").is_empty());
    }

    #[test]
    fn registry_paths_assign_a_language() {
        let p = policy("registry: {Insta Snapshot: {type: data, paths: ['**/snapshots/*.snap']}}");
        assert_eq!(p.assigned("a/snapshots/x.snap"), Some("Insta Snapshot"));
        assert_eq!(p.assigned("a/x.snap"), None);
    }
}
