//! npm manifests (`package.json`), read statically (docs/design/package-standards.md).
//!
//! One record per manifest. Facts only: the name, whether npm will refuse to publish it, the
//! dependency ranges, a lockfile beside the manifest or at a workspace root, the scripts a check
//! can run, and whether CI runs an install that may rewrite the lockfile (`npm install`, or
//! `pnpm install` without `--frozen-lockfile`). Thresholds live in the manifest.

use crate::manifest::is_wildcard;
use crate::measure::string_list;
use crate::workflows::{disabled, read_yaml, workflows};
use regex::Regex;
use serde_json::{Value, json};
use std::path::Path;

/// Checkout inputs shared by every manifest in this invocation.
pub struct Packages<'a> {
    root: &'a Path,
    workflows: Vec<(String, Value)>,
    workspace: Vec<(Regex, bool)>,
    root_lock: &'static str,
}

impl<'a> Packages<'a> {
    /// Discover the workflows, workspace patterns and root lockfile once.
    pub fn read(root: &'a Path) -> Self {
        let workflows = workflows(root)
            .filter_map(|e| {
                let doc = read_yaml(e.path())?;
                Some((e.file_name().to_string_lossy().into_owned(), doc))
            })
            .collect();
        let doc = read_yaml(&root.join("pnpm-workspace.yaml")).unwrap_or_default();
        let workspace = string_list(&doc["packages"])
            .filter_map(|pattern| {
                let glob = seikika_connect::files::glob(pattern.trim_start_matches('!')).ok()?;
                Some((glob, pattern.starts_with('!')))
            })
            .collect();
        Self {
            root,
            workflows,
            workspace,
            root_lock: lockfile(root).unwrap_or_default(),
        }
    }

    /// Measure a manifest using the nearest lockfile and applicable install steps.
    pub fn analyse(&self, rel: &str) -> Value {
        let root = self.root;
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        let pkg: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let (requirements, wildcard_ranges, git_ranges) = ranges(&pkg);
        let dir = package_dir(rel);
        // A nested lockfile takes precedence over the workspace root.
        let lock = root
            .join(&dir)
            .ancestors()
            .take_while(|p| *p != root)
            .find_map(lockfile)
            .unwrap_or(self.root_lock);
        let (unlocked, frozen) = self.installs(&dir, lock);
        json!({
            "path": rel,
            "name": pkg["name"].as_str().unwrap_or("").trim(),
            "version": pkg["version"].as_str().unwrap_or("").trim(),
            "private": pkg["private"].as_bool().unwrap_or(false),
            "publishAccess": pkg["publishConfig"]["access"].as_str().unwrap_or(""),
            "descriptionChars": pkg["description"].as_str().unwrap_or("").trim().chars().count() as i64,
            "engines": pkg["engines"]["node"].as_str().map(|s| !s.trim().is_empty()).unwrap_or(false),
            "requirements": requirements,
            "wildcardRanges": wildcard_ranges,
            "gitRanges": git_ranges,
            "lockfile": lock,
            "checkScripts": check_scripts(&pkg["scripts"]),
            "ciUsesInstall": unlocked,
            "ciFrozenInstalls": frozen,
            "secretHits": seikika_connect::facts::hygiene::secrets(rel, &text),
        })
    }

    /// Inspect literal run steps. An unrelated sibling never inherits a step's working directory.
    fn installs(&self, dir: &str, lock: &str) -> (bool, Vec<String>) {
        let workspace = lock == "pnpm-lock.yaml" && self.workspace_member(dir);
        let mut unlocked = false;
        let mut frozen = Vec::new();
        for (file, doc) in &self.workflows {
            for (name, job) in doc["jobs"].as_object().into_iter().flatten() {
                if disabled(job) {
                    continue;
                }
                let workflow = format!("{file}/{name}");
                for step in job["steps"].as_array().into_iter().flatten() {
                    if disabled(step) {
                        continue;
                    }
                    let cwd = [
                        &step["working-directory"],
                        &job["defaults"]["run"]["working-directory"],
                        &doc["defaults"]["run"]["working-directory"],
                    ]
                    .into_iter()
                    .find_map(Value::as_str)
                    .unwrap_or(".");
                    let strict =
                        step["continue-on-error"].is_null() && job["continue-on-error"].is_null();
                    let (unsafe_step, commands) =
                        step_installs(step, cwd, dir, workspace, lock, strict, &workflow);
                    unlocked |= unsafe_step;
                    frozen.extend(commands);
                }
            }
        }
        frozen.sort();
        (unlocked, frozen)
    }

    fn workspace_member(&self, dir: &str) -> bool {
        if dir == "." {
            return true;
        }
        if self.root.join(dir).join("pnpm-lock.yaml").exists() {
            return false;
        }
        let mut included = false;
        for (pattern, excluded) in &self.workspace {
            if pattern.is_match(dir) {
                if *excluded {
                    return false;
                }
                included = true;
            }
        }
        included
    }
}

fn ranges(pkg: &Value) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut all = Vec::new();
    let mut wild = Vec::new();
    let mut git = Vec::new();
    for section in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        let Some(obj) = pkg[section].as_object() else {
            continue;
        };
        for (name, spec) in obj {
            let spec = spec.as_str().unwrap_or("");
            let shown = format!("{name}@{spec}");
            if is_wildcard(spec) {
                wild.push(shown.clone());
            }
            if is_remote(spec) {
                git.push(shown.clone());
            }
            all.push(shown);
        }
    }
    all.sort();
    wild.sort();
    git.sort();
    (all, wild, git)
}

// Only the per-package analyzer includes GitHub shorthand in gitRanges.
fn is_remote(spec: &str) -> bool {
    crate::manifest::is_remote(spec) || github_shorthand(spec.trim())
}

fn github_shorthand(spec: &str) -> bool {
    let repo = spec.split('#').next().unwrap_or(spec);
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && owner
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && !name.is_empty()
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn lockfile(dir: &Path) -> Option<&'static str> {
    [
        "package-lock.json",
        "npm-shrinkwrap.json",
        "pnpm-lock.yaml",
        "yarn.lock",
    ]
    .into_iter()
    .find(|name| recognizable_lockfile(&dir.join(name), name))
}

fn recognizable_lockfile(path: &Path, name: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    match name {
        "package-lock.json" | "npm-shrinkwrap.json" => serde_json::from_str::<Value>(&text)
            .is_ok_and(|lock| lock["lockfileVersion"].as_u64().is_some_and(|v| v > 0)),
        "pnpm-lock.yaml" => serde_norway::from_str::<Value>(&text)
            .is_ok_and(|lock| lock_version(&lock["lockfileVersion"])),
        "yarn.lock" => {
            text.lines().any(|line| line.trim() == "# yarn lockfile v1")
                || serde_norway::from_str::<Value>(&text)
                    .is_ok_and(|lock| lock_version(&lock["__metadata"]["version"]))
        }
        _ => false,
    }
}

fn lock_version(value: &Value) -> bool {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|v| v.parse().ok()))
        .is_some_and(|version| version.is_finite() && version > 0.0)
}

fn check_scripts(scripts: &Value) -> i64 {
    ["test", "build", "check", "typecheck"]
        .iter()
        .filter(|k| {
            scripts[**k].as_str().is_some_and(|script| {
                !matches!(
                    script.trim().trim_end_matches(';').trim(),
                    "" | "true" | ":" | "exit 0"
                )
            })
        })
        .count() as i64
}

fn package_dir(rel: &str) -> String {
    Path::new(rel)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ".".into())
}

fn step_installs(
    step: &Value,
    cwd: &str,
    dir: &str,
    workspace: bool,
    lock: &str,
    strict: bool,
    workflow: &str,
) -> (bool, Vec<String>) {
    let mut unlocked = false;
    let mut frozen = Vec::new();
    let cwd = cwd.strip_prefix("./").unwrap_or(cwd).trim_end_matches('/');
    let run = step["run"].as_str().unwrap_or("").trim();
    let standalone = !run.contains('\n') && strict;
    for line in run.lines().flat_map(|l| l.split([';', '&', '|'])) {
        let line = line.split('#').next().unwrap_or("").trim();
        let words: Vec<_> = line.split_whitespace().collect();
        if cwd != dir && !(workspace && cwd == "." && words.first() == Some(&"pnpm")) {
            continue;
        }
        unlocked |= unlocked_install(&words);
        if standalone && line == run && frozen_install(&words, lock) {
            frozen.push(format!("{} ({cwd}): {}", workflow, words.join(" ")));
        }
    }
    (unlocked, frozen)
}

// Only attribute whole installs in the supported literal syntax. Do not expose arbitrary
// shell text or registry credentials in evidence.
fn frozen_install(words: &[&str], lock: &str) -> bool {
    let flags = match words {
        ["npm", "ci", flags @ ..]
            if matches!(lock, "package-lock.json" | "npm-shrinkwrap.json") =>
        {
            flags
        }
        ["pnpm", "install" | "i", flags @ ..]
            if lock == "pnpm-lock.yaml" && flags.contains(&"--frozen-lockfile") =>
        {
            flags
        }
        _ => return false,
    };
    flags.iter().all(|f| {
        matches!(
            *f,
            "--frozen-lockfile" | "--ignore-scripts" | "--no-audit" | "--no-fund"
        )
    })
}

fn unlocked_install(words: &[&str]) -> bool {
    match words {
        ["npm", "install" | "i", ..] => true,
        ["pnpm", "install" | "i", rest @ ..] => {
            !rest.contains(&"--frozen-lockfile") || rest.contains(&"--no-frozen-lockfile")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch;
    #[test]
    fn noop_scripts_do_not_supply_checks() {
        let scripts = json!({"test":" true; ", "build":"exit 0", "typecheck":":", "check":"tsc"});
        assert_eq!(check_scripts(&scripts), 1);
    }

    #[test]
    fn empty_check_scripts_and_lockfile_placeholders_are_rejected() {
        let tmp = scratch(&[
            (
                "package.json",
                r#"{"scripts":{"test":" ","build":null,"check":false,"typecheck":"tsc --noEmit"}}"#,
            ),
            ("package-lock.json", "{}"),
        ]);
        let rec = Packages::read(tmp.path()).analyse("package.json");
        assert_eq!(rec["checkScripts"], 1);
        assert_eq!(rec["lockfile"], "");
    }

    #[test]
    fn a_private_package_with_a_lockfile_and_npm_ci_is_bounded() {
        let manifest = r#"{
            "name": "focused",
            "private": true,
            "description": "The UI",
            "engines": {"node": "22"},
            "scripts": {"build": "vite build", "test": "vitest"},
            "dependencies": {"react": "19.3.1", "local": "file:../local"}
        }"#;
        let tmp = scratch(&[
            ("pnpm-lock.yaml", "lockfileVersion: 9"),
            ("npm/ui/package.json", manifest),
            ("npm/ui/package-lock.json", "{\"lockfileVersion\":3}\n"),
            (
                ".github/workflows/ci.yml",
                "jobs:\n  ui:\n    defaults: {run: {working-directory: ui}}\n    steps:\n      - run: npm ci\n",
            ),
        ]);
        let rec = Packages::read(tmp.path()).analyse("npm/ui/package.json");
        assert_eq!(rec["name"], "focused");
        assert_eq!(rec["private"], true);
        assert_eq!(rec["lockfile"], "package-lock.json");
        assert_eq!(rec["wildcardRanges"], json!([]));
        assert_eq!(rec["gitRanges"], json!([]));
        assert_eq!(rec["checkScripts"], 2);
        assert_eq!(rec["engines"], true);
        assert_eq!(rec["ciUsesInstall"], false);
        assert_eq!(rec["secretHits"], json!([]));
    }

    #[test]
    fn a_star_and_a_git_url_and_npm_install_are_named() {
        let manifest = "{\n  \"name\": \"\",\n  \"dependencies\": {\"leftpad\": \"*\", \"other\": \"git+https://example.invalid/leftpad\"},\n  \"note\": \"AKIAIOSFODNN7EXAMPLE\"\n}\n";
        let tmp = scratch(&[
            ("app/package.json", manifest),
            (
                ".github/workflows/ci.yml",
                "jobs:\n  app:\n    defaults: {run: {working-directory: app}}\n    steps:\n      - run: npm install --no-audit\n",
            ),
        ]);
        let rec = Packages::read(tmp.path()).analyse("app/package.json");
        assert_eq!(rec["name"], "");
        assert_eq!(rec["private"], false);
        assert_eq!(rec["wildcardRanges"], json!(["leftpad@*"]));
        assert_eq!(
            rec["gitRanges"],
            json!(["other@git+https://example.invalid/leftpad"])
        );
        assert_eq!(rec["lockfile"], "");
        assert_eq!(rec["ciUsesInstall"], true);
        assert_eq!(
            rec["secretHits"],
            json!(["app/package.json:4 aws-access-key"])
        );
    }

    #[test]
    fn caret_ranges_are_bounded_and_workspace_stars_are_local() {
        assert!(!is_wildcard("^19.0.0"));
        assert!(!is_wildcard("~1.2.3"));
        assert!(!is_wildcard("workspace:*"));
        assert!(is_wildcard("*"));
        assert!(is_wildcard(">=1"));
        assert!(is_wildcard("1.x"));
        assert!(is_wildcard("latest"));
        assert!(!is_remote("file:../ui"));
        assert!(is_remote("github:left/pad"));
        assert!(is_remote("left/pad#v1.0.0"));
        assert!(is_remote("left/pad"));
        assert!(!is_remote("../left/pad"));
        assert!(!is_remote("workspace:../left/pad"));
        assert!(!is_remote("npm:@scope/pad@^1.0.0"));
        assert!(is_remote("https://example.invalid/pkg.tgz"));
    }

    #[test]
    fn a_nested_package_uses_the_workspace_root_pnpm_lockfile() {
        let tmp = scratch(&[
            (
                "package.json",
                r#"{"name":"root","private":true,"packageManager":"pnpm@10.0.0"}"#,
            ),
            ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
            (
                "apps/web/package.json",
                r#"{"name":"web","private":true,"scripts":{"build":"vite build"}}"#,
            ),
            (
                ".github/workflows/ci.yml",
                "jobs:\n  web:\n    defaults: {run: {working-directory: apps/web}}\n    steps:\n      - run: pnpm install --frozen-lockfile\n",
            ),
        ]);
        let rec = Packages::read(tmp.path()).analyse("apps/web/package.json");
        assert_eq!(rec["lockfile"], "pnpm-lock.yaml");
        assert_eq!(rec["ciUsesInstall"], false);
    }

    #[test]
    fn frozen_install_tracks_membership_and_step_scope() {
        let tmp = scratch(&[
            ("pnpm-workspace.yaml", "packages: ['apps/*', '!apps/extra']"),
            (
                ".github/workflows/check.yml",
                r#"jobs:
  build:
    steps:
      - run: pnpm install --frozen-lockfile
      - working-directory: app
        run: npm ci
      - run: npm install
      - run: echo npm ci
      - if: false
        working-directory: other
        run: npm ci
      - run: pnpm install --frozen-lockfile --filter foo
      - run: |
          cd other
          pnpm install --frozen-lockfile
      - run: echo start && pnpm install --frozen-lockfile
      - run: pnpm install --frozen-lockfile
        continue-on-error: true
"#,
            ),
        ]);
        let packages = Packages::read(tmp.path());
        // Replacing a workflow affects only the next invocation.
        std::fs::write(tmp.path().join(".github/workflows/check.yml"), "jobs: {}").unwrap();
        let fresh = Packages::read(tmp.path());
        assert!(fresh.installs("apps/web", "pnpm-lock.yaml").1.is_empty());
        let check = |dir| packages.installs(dir, "pnpm-lock.yaml");
        assert_eq!(
            check("apps/web"),
            (
                false,
                vec!["check.yml/build (.): pnpm install --frozen-lockfile".into()]
            )
        );
        assert!(check("apps/extra").1.is_empty());
        assert!(check("nested").1.is_empty());
        assert!(check(".").0);
        assert_eq!(
            packages.installs("app", "package-lock.json"),
            (false, vec!["check.yml/build (app): npm ci".into()])
        );
        assert!(packages.installs("other", "package-lock.json").1.is_empty());
    }

    #[test]
    fn pnpm_install_without_frozen_lockfile_is_unlocked() {
        let tmp = scratch(&[
            ("apps/web/package.json", r#"{"name":"web","private":true}"#),
            ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
            (
                ".github/workflows/ci.yml",
                "jobs:\n  web:\n    defaults: {run: {working-directory: apps/web}}\n    steps:\n      - run: pnpm i\n",
            ),
        ]);
        let rec = Packages::read(tmp.path()).analyse("apps/web/package.json");
        assert_eq!(rec["lockfile"], "pnpm-lock.yaml");
        assert_eq!(rec["ciUsesInstall"], true);
        assert!(unlocked_install(&["pnpm", "install"]));
        assert!(unlocked_install(&["pnpm", "i"]));
        assert!(!unlocked_install(&["pnpm", "install", "--frozen-lockfile"]));
        assert!(!unlocked_install(&["pnpm", "i", "--frozen-lockfile"]));
        assert!(!unlocked_install(&["npm", "ci"]));
    }

    #[test]
    fn this_repository_catalogues_the_public_pnpm_packages() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let packages = Packages::read(&root);
        let ui = packages.analyse("npm/ui/package.json");
        assert_eq!(ui["name"], "seikika-portal-ui");
        assert_eq!(ui["private"], true);
        assert_eq!(ui["lockfile"], "pnpm-lock.yaml");
        assert!(ui["checkScripts"].as_i64().unwrap() >= 1);
        assert!(ui["descriptionChars"].as_i64().unwrap_or_default() >= 20);
        assert_eq!(ui["engines"], true);
        assert_eq!(ui["wildcardRanges"], json!([]));
        assert_eq!(ui["gitRanges"], json!([]));
        // CI uses the frozen workspace lockfile.
        assert_eq!(ui["ciUsesInstall"], false);
        assert!(
            ui["ciFrozenInstalls"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x == "ci.yml/ui (.): pnpm install --frozen-lockfile")
        );
        for manifest in ["npm/ui-kit/package.json", "npm/report-ui/package.json"] {
            let package = packages.analyse(manifest);
            assert_eq!(package["private"], false);
            assert_eq!(package["publishAccess"], "public");
            assert_eq!(package["lockfile"], "pnpm-lock.yaml");
        }
        let builder = packages.analyse("experiments/typescript-builder/package.json");
        assert_eq!(builder["name"], "seikika-manifest-builder-prototype");
        assert_eq!(builder["private"], true);
        assert_eq!(builder["lockfile"], "package-lock.json");
        assert!(builder["checkScripts"].as_i64().unwrap() >= 1);
        assert_eq!(builder["ciUsesInstall"], false);
        assert!(builder["descriptionChars"].as_i64().unwrap_or_default() >= 20);
        assert_eq!(builder["engines"], true);
    }
}
