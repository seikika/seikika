//! Resolution over small checkouts written to a temporary directory: one test per question the
//! resolver answers (what the file is, what owns it, what checks it), and the records that feed the
//! reserved Language and Unit kinds.

use seikika_languages::{Resolution, Resolver, Status, files, records};
use seikika_model::languages::Languages;
use serde_json::Value;
use std::path::Path;

fn checkout(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
    dir
}

fn cfg(yaml: &str) -> Languages {
    serde_norway::from_str(yaml).unwrap()
}

fn resolve(root: &Path, cfg: Languages, path: &str) -> Resolution {
    let one = Resolver::new(root, cfg.clone())
        .unwrap()
        .resolve(path)
        .unwrap();
    let all = Resolver::with_files(root, cfg, &files(root))
        .unwrap()
        .resolve(path)
        .unwrap();
    assert_eq!(
        one, all,
        "per-path and whole-checkout resolution of {path} differ"
    );
    one
}

fn unit_ids(r: &Resolution) -> Vec<&str> {
    r.units.iter().map(|u| u.id.as_str()).collect()
}

const RUST: &str = r#"
units:
  attach:
    cargo: {kind: Crate, id: "crate:{name}"}
    npm: {kind: PackageJson, id: "package-json:{manifest}"}
    repository: {kind: Repository, id: "repo:acme/app"}
profiles:
  Rust:
    tools:
      - {tool: rustfmt, role: formatter, mode: file}
      - {tool: clippy, role: linter, mode: unit}
    standards: {viaUnit: [crate-health], viaLanguage: [rust-style]}
    review: {checklists: [review/rust.md]}
    skill: edit-rust
  YAML:
    tools: [{tool: yamllint, role: linter, mode: file}]
    dialects:
      github-workflow:
        paths: [.github/workflows/*.yml]
        tools: [{tool: actionlint, role: linter, mode: file}]
        standards: {viaLanguage: [ci-security]}
exclude:
  - {paths: ["**/golden/**"], except: ["**/golden/keep.rs"], reason: test data}
"#;

fn cargo_workspace() -> tempfile::TempDir {
    checkout(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        (
            "crates/core/Cargo.toml",
            "[package]\nname = \"acme-core\"\nversion = \"0.1.0\"\n",
        ),
        (
            "crates/core/src/lib.rs",
            "pub fn answer() -> u32 {\n    42\n}\n",
        ),
        ("crates/core/tests/golden/data.rs", "fn main() {}\n"),
        ("crates/core/tests/golden/keep.rs", "fn main() {}\n"),
        (".github/workflows/ci.yml", "on: push\njobs: {}\n"),
        ("config.yml", "a: 1\n"),
    ])
}

#[test]
fn a_rust_file_has_its_language_units_and_checks() {
    let dir = cargo_workspace();
    let r = resolve(dir.path(), cfg(RUST), "crates/core/src/lib.rs");
    assert_eq!(r.class.language.as_deref(), Some("Rust"));
    assert_eq!(r.id.as_deref(), Some("language:rust"));
    assert_eq!(r.kind.as_deref(), Some("programming"));
    assert_eq!(r.status, Status::Profiled);
    assert!(r.exists);
    assert_eq!(
        unit_ids(&r),
        [
            "unit:cargo/crates/core",
            "unit:cargo/.",
            "unit:repository/."
        ]
    );
    assert_eq!(r.units[0].name.as_deref(), Some("acme-core"));
    assert_eq!(r.units[0].subject.as_deref(), Some("crate:acme-core"));
    // A workspace root is not a project of its own, so it names no subject.
    assert_eq!(r.units[1].subject, None);
    assert_eq!(r.units[2].subject.as_deref(), Some("repo:acme/app"));
    let checks: Vec<(&str, &str, &str)> = r
        .checks
        .iter()
        .map(|c| (c.tool.as_str(), c.mode.as_str(), c.measured))
        .collect();
    assert_eq!(
        checks,
        [("rustfmt", "file", "now"), ("clippy", "unit", "last run")]
    );
    let standards: Vec<(&str, &str)> = r
        .standards
        .iter()
        .map(|s| (s.scorecard.as_str(), s.via.as_str()))
        .collect();
    assert_eq!(
        standards,
        [("rust-style", "language"), ("crate-health", "unit")]
    );
    assert_eq!(r.checklists, ["review/rust.md"]);
    assert_eq!(r.skill.as_deref(), Some("edit-rust"));
}

#[test]
fn a_path_that_does_not_exist_yet_resolves_from_its_name() {
    let dir = cargo_workspace();
    let r = resolve(dir.path(), cfg(RUST), "crates/core/src/new_module.rs");
    assert!(!r.exists);
    assert_eq!(r.class.language.as_deref(), Some("Rust"));
    assert_eq!(r.units[0].id, "unit:cargo/crates/core");
    assert_eq!(r.status, Status::Profiled);
}

#[test]
fn a_dialect_adds_its_tools_and_standards() {
    let dir = cargo_workspace();
    let r = resolve(dir.path(), cfg(RUST), ".github/workflows/ci.yml");
    assert_eq!(r.class.language.as_deref(), Some("YAML"));
    assert_eq!(r.dialects, ["github-workflow"]);
    let tools: Vec<(&str, &str)> = r
        .checks
        .iter()
        .map(|c| (c.tool.as_str(), c.via.as_str()))
        .collect();
    assert_eq!(
        tools,
        [
            ("yamllint", "language"),
            ("actionlint", "dialect github-workflow")
        ]
    );
    assert_eq!(r.standards[0].scorecard, "ci-security");
    let plain = resolve(dir.path(), cfg(RUST), "config.yml");
    assert!(plain.dialects.is_empty());
    assert_eq!(plain.checks.len(), 1);
}

#[test]
fn an_exclusion_takes_a_file_out_unless_excepted() {
    let dir = cargo_workspace();
    let r = resolve(dir.path(), cfg(RUST), "crates/core/tests/golden/data.rs");
    assert_eq!(r.status, Status::Excluded);
    assert_eq!(
        r.excluded.as_ref().map(|e| e.reason.as_str()),
        Some("test data")
    );
    assert!(r.checks.is_empty());
    let kept = resolve(dir.path(), cfg(RUST), "crates/core/tests/golden/keep.rs");
    assert_eq!(kept.status, Status::Profiled);
}

#[test]
fn a_language_without_a_profile_is_unprofiled() {
    let dir = checkout(&[("lib/a.rb", "puts 1\n")]);
    let r = resolve(dir.path(), cfg(RUST), "lib/a.rb");
    assert_eq!(r.class.language.as_deref(), Some("Ruby"));
    assert_eq!(r.status, Status::Unprofiled);
    assert!(r.checks.is_empty());
    assert_eq!(unit_ids(&r), ["unit:repository/."]);
}

#[test]
fn every_file_tools_reach_unprofiled_files_but_not_skipped_ones() {
    let dir = checkout(&[("a.rb", "puts 1\n"), ("vendor/b.rb", "puts 2\n")]);
    let c = cfg("everyFile:\n  - {tool: typos, role: linter, mode: file, skip: [vendor]}\n");
    let r = resolve(dir.path(), c.clone(), "a.rb");
    assert_eq!(r.checks[0].tool, "typos");
    assert_eq!(r.checks[0].via, "every file");
    let skipped = resolve(dir.path(), c, "vendor/b.rb");
    assert!(skipped.checks.iter().all(|c| c.tool != "typos"));
}

#[test]
fn language_standard_gaps_use_each_files_effective_policy() {
    let dir = checkout(&[
        (
            ".gitattributes",
            "generated.py linguist-generated\nthird_party.py linguist-vendored\n",
        ),
        ("src/lib.rs", "pub fn run() {}\n"),
        ("src/covered.py", "print('covered')\n"),
        ("src/gap.py", "print('gap')\n"),
        ("src/ignored.py", "print('ignored')\n"),
        ("generated.py", "print('generated')\n"),
        ("third_party.py", "print('third party')\n"),
        ("scratch.rb", "puts 1\n"),
    ]);
    let policy = cfg(r#"
exclude:
  - {paths: [src/ignored.py], reason: test input}
everyFile:
  - {tool: typos, role: spelling, mode: file}
profiles:
  Rust:
    standards: {viaUnit: [rust-code]}
  Python:
    tools:
      - {tool: ruff, role: linter, mode: file}
    dialects:
      product:
        paths: [src/covered.py]
        standards: {viaLanguage: [python-code]}
"#);
    let files = files(dir.path());
    let resolver = Resolver::with_files(dir.path(), policy, &files).unwrap();
    let records = records(&resolver, &files);
    let language = |id| &records.iter().find(|(_, name, _)| name == id).unwrap().2;
    let python = language("language:python");
    assert_eq!(python["files"], 5);
    assert_eq!(python["ungovernedFiles"], 0);
    assert_eq!(python["standardScopeFiles"], 2);
    assert_eq!(python["filesWithoutStandards"], 1);
    assert_eq!(
        python["standardGapExamples"],
        serde_json::json!(["src/gap.py"])
    );
    assert_eq!(language("language:rust")["filesWithoutStandards"], 0);
    assert_eq!(language("language:ruby")["filesWithoutStandards"], 1);
}

#[test]
fn npm_and_pnpm_workspaces_are_roots_and_their_packages_units() {
    let dir = checkout(&[
        ("package.json", r#"{"name": "root", "private": true}"#),
        ("pnpm-workspace.yaml", "packages: [apps/*]\n"),
        ("apps/web/package.json", r#"{"name": "@acme/web"}"#),
        ("apps/web/src/main.ts", "export const a = 1;\n"),
    ]);
    let r = resolve(dir.path(), cfg(RUST), "apps/web/src/main.ts");
    assert_eq!(r.class.language.as_deref(), Some("TypeScript"));
    assert_eq!(
        unit_ids(&r),
        ["unit:npm/apps/web", "unit:npm/.", "unit:repository/."]
    );
    assert_eq!(r.units[0].name.as_deref(), Some("@acme/web"));
    assert_eq!(
        r.units[0].subject.as_deref(),
        Some("package-json:apps/web/package.json")
    );
    assert_eq!(
        r.units[1].subject, None,
        "a workspace root names no subject"
    );
}

#[test]
fn python_and_go_modules_are_units() {
    let dir = checkout(&[
        ("tools/pyproject.toml", "[project]\nname = \"acme-tools\"\n"),
        ("tools/acme/cli.py", "print('hi')\n"),
        ("svc/go.mod", "module example.com/acme/svc\n\ngo 1.22\n"),
        ("svc/main.go", "package main\n\nfunc main() {}\n"),
    ]);
    let py = resolve(dir.path(), cfg("{}"), "tools/acme/cli.py");
    assert_eq!(py.units[0].id, "unit:python/tools");
    assert_eq!(py.units[0].name.as_deref(), Some("acme-tools"));
    let go = resolve(dir.path(), cfg("{}"), "svc/main.go");
    assert_eq!(go.units[0].id, "unit:go/svc");
    assert_eq!(go.units[0].name.as_deref(), Some("example.com/acme/svc"));
    assert_eq!(go.class.language.as_deref(), Some("Go"));
}

#[test]
fn portal_manifests_and_globs_make_units() {
    let dir = checkout(&[
        ("packages/shell/seikika-package.yaml", "name: shell\n"),
        ("packages/shell/fragments/a.yaml", "a: 1\n"),
        ("services/api/handler.rb", "puts 1\n"),
    ]);
    let c = cfg(r#"
units:
  manifests: {standard-package: seikika-package.yaml}
  globs: [{ecosystem: service, paths: [services/*]}]
  attach:
    standard-package: {kind: StandardPackage, id: "standard-package:{manifest}"}
"#);
    let pkg = resolve(dir.path(), c.clone(), "packages/shell/fragments/a.yaml");
    assert_eq!(pkg.units[0].id, "unit:standard-package/packages/shell");
    assert_eq!(
        pkg.units[0].subject.as_deref(),
        Some("standard-package:packages/shell/seikika-package.yaml")
    );
    let svc = resolve(dir.path(), c, "services/api/handler.rb");
    assert_eq!(svc.units[0].id, "unit:service/services/api");
}

#[test]
fn a_shebang_names_the_language_of_a_file_without_an_extension() {
    let dir = checkout(&[
        ("bin/deploy", "#!/usr/bin/env python3\nprint('x')\n"),
        ("bin/run", "#!/bin/sh\necho hi\n"),
    ]);
    let py = resolve(dir.path(), cfg("{}"), "bin/deploy");
    assert_eq!(py.class.language.as_deref(), Some("Python"));
    assert_eq!(py.class.strategy, "shebang");
    let sh = resolve(dir.path(), cfg("{}"), "bin/run");
    assert_eq!(sh.class.language.as_deref(), Some("Shell"));
}

#[test]
fn the_registry_declares_a_language_linguist_does_not_know() {
    let dir = checkout(&[("rules/allow.cel", "a == b\n"), ("data/x.special", "x\n")]);
    let c = cfg(r#"
registry:
  CEL: {type: programming, extensions: [.cel]}
  Special: {type: data, paths: [data/**]}
"#);
    let r = resolve(dir.path(), c.clone(), "rules/allow.cel");
    assert_eq!(r.class.language.as_deref(), Some("CEL"));
    assert_eq!(r.id.as_deref(), Some("language:cel"));
    assert_eq!(r.kind.as_deref(), Some("programming"));
    let p = resolve(dir.path(), c, "data/x.special");
    assert_eq!(p.class.language.as_deref(), Some("Special"));
}

#[test]
fn prefer_settles_an_extension_linguist_leaves_ambiguous() {
    // `.cue` is CUE or a Cue Sheet, and no heuristic or popular language decides between them.
    let dir = checkout(&[("config/a.cue", "a: 1\n")]);
    let open = resolve(dir.path(), cfg("{}"), "config/a.cue");
    assert_eq!(open.class.language, None);
    assert_eq!(open.class.candidates, ["CUE", "Cue Sheet"]);
    let r = resolve(dir.path(), cfg("prefer: {.cue: CUE}\n"), "config/a.cue");
    assert_eq!(r.class.language.as_deref(), Some("CUE"));
}

#[test]
fn a_binary_file_has_no_language() {
    let dir = checkout(&[("assets/blob.dat", "a\0b\0c")]);
    let r = resolve(dir.path(), cfg("{}"), "assets/blob.dat");
    assert!(r.class.binary);
    assert_eq!(r.class.language, None);
    assert_eq!(r.status, Status::Unknown);
}

#[test]
fn gitattributes_override_linguist() {
    let dir = checkout(&[
        (
            ".gitattributes",
            "*.inc linguist-language=PHP\ngen/** linguist-generated\nnotes/*.md -linguist-documentation\n",
        ),
        ("src/a.inc", "<?php echo 1;\n"),
        ("gen/out.rs", "fn main() {}\n"),
    ]);
    let r = resolve(dir.path(), cfg(RUST), "src/a.inc");
    assert_eq!(r.class.language.as_deref(), Some("PHP"));
    assert_eq!(r.class.strategy, "gitattributes");
    let generated = resolve(dir.path(), cfg(RUST), "gen/out.rs");
    assert!(generated.class.generated);
    assert_eq!(generated.status, Status::Ignored);
}

#[test]
fn a_lockfile_is_generated_and_ignored() {
    let dir = cargo_workspace();
    std::fs::write(dir.path().join("Cargo.lock"), "version = 4\n").unwrap();
    let r = resolve(dir.path(), cfg(RUST), "Cargo.lock");
    assert!(r.class.generated);
    assert_eq!(r.status, Status::Ignored);
}

fn record<'a>(out: &'a [(&'static str, String, Value)], id: &str) -> &'a Value {
    &out.iter()
        .find(|(_, i, _)| i == id)
        .unwrap_or_else(|| panic!("no record {id}"))
        .2
}

#[test]
fn records_describe_every_language_and_unit() {
    let dir = cargo_workspace();
    let all = files(dir.path());
    let r = Resolver::with_files(dir.path(), cfg(RUST), &all).unwrap();
    let out = records(&r, &all);
    let kinds: Vec<&str> = out.iter().map(|(k, _, _)| *k).collect();
    assert!(kinds.iter().all(|k| *k == "language" || *k == "unit"));
    let rust = record(&out, "language:rust");
    assert_eq!(rust["name"], "Rust");
    assert_eq!(rust["slug"], "rust");
    assert_eq!(rust["type"], "programming");
    assert_eq!(rust["files"], 3);
    assert_eq!(rust["excludedFiles"], 1);
    assert_eq!(rust["profiled"], true);
    assert_eq!(rust["coverage"], "yes");
    assert_eq!(rust["leftOutFiles"], 1, "its excluded file is left out");
    assert_eq!(rust["skill"], "edit-rust");
    assert_eq!(
        rust["share"], 100.0,
        "YAML and TOML are data, so Rust is all the detectable code"
    );
    let yaml = record(&out, "language:yaml");
    assert_eq!(yaml["dialects"], serde_json::json!(["github-workflow"]));
    assert!(
        yaml["share"].is_null(),
        "data does not count toward the share, so it has none rather than 0%"
    );
    let core = record(&out, "unit:cargo/crates/core");
    assert_eq!(core["subject"], "crate:acme-core");
    assert_eq!(core["parent"], "unit:cargo/.");
    assert_eq!(core["primaryLanguage"], "language:rust");
    let root = record(&out, "unit:repository/.");
    assert_eq!(root["parent"], Value::Null);
    assert_eq!(root["files"], all.len());
}

#[test]
fn prefer_ignores_case_and_takes_the_longest_extension() {
    let dir = checkout(&[("config/a.cue", "a: 1\n")]);
    let r = resolve(dir.path(), cfg("prefer: {.CUE: CUE}\n"), "config/new.Cue");
    assert_eq!(r.class.language.as_deref(), Some("CUE"));
    assert_eq!(r.class.strategy, "prefer");
    let c = cfg("prefer: {.cue: CUE, .sheet.cue: Cue Sheet}\n");
    let r = resolve(dir.path(), c, "config/album.sheet.cue");
    assert_eq!(r.class.language.as_deref(), Some("Cue Sheet"));
}

#[test]
fn only_gitattributes_vendors_a_file_out_of_policy() {
    let dir = checkout(&[
        (".gitattributes", "third/** linguist-vendored\n"),
        (".github/dependabot.yml", "version: 2\n"),
        ("third/lib.rb", "puts 1\n"),
    ]);
    let c = cfg("everyFile:\n  - {tool: typos, role: linter, mode: file}\n");
    // Linguist's vendor.yml lists .github/, but a portal maintains it.
    let github = resolve(dir.path(), c.clone(), ".github/dependabot.yml");
    assert!(github.class.vendored);
    assert_ne!(github.status, Status::Ignored);
    let third = resolve(dir.path(), c, "third/lib.rb");
    assert_eq!(third.status, Status::Ignored);
    assert_eq!(
        third.checks[0].tool, "typos",
        "everyFile tools reach ignored files"
    );
}

#[test]
fn every_file_tools_reach_excluded_files() {
    let dir = checkout(&[("golden/a.rb", "puts 1\n")]);
    let c = cfg(
        "everyFile:\n  - {tool: typos, role: linter, mode: file}\nexclude:\n  - {paths: [golden/**], reason: test data}\n",
    );
    let r = resolve(dir.path(), c, "golden/a.rb");
    assert_eq!(r.status, Status::Excluded);
    assert_eq!(r.checks[0].tool, "typos");
}

#[cfg(unix)]
#[test]
fn records_skip_symbolic_links() {
    let outside = checkout(&[("secret.rb", "puts 1\n")]);
    let dir = checkout(&[("a.rb", "puts 1\n")]);
    std::os::unix::fs::symlink(outside.path().join("secret.rb"), dir.path().join("b.rb")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("a.rb"), dir.path().join("c.rb")).unwrap();
    let all = vec!["a.rb".to_owned(), "b.rb".to_owned(), "c.rb".to_owned()];
    let r = Resolver::with_files(dir.path(), cfg("{}"), &all).unwrap();
    let out = records(&r, &all);
    assert_eq!(record(&out, "language:ruby")["files"], 1);
}

#[test]
fn outside_git_a_seikika_portal_resolves_the_directory_it_sits_in() {
    // The temporary directory is outside any git work tree.
    let dir = checkout(&[
        (".seikika/seikika.yaml", "{}\n"),
        ("src/a.rs", "fn a() {}\n"),
    ]);
    let root = seikika_languages::checkout_root(&dir.path().join(".seikika"), None);
    assert_eq!(root, dir.path());
    let elsewhere = seikika_languages::checkout_root(&dir.path().join("portal"), None);
    assert_eq!(elsewhere, dir.path().join("portal"));
}

#[test]
fn a_pyproject_that_only_configures_tools_is_no_unit() {
    let dir = checkout(&[
        ("pyproject.toml", "[tool.ruff]\nline-length = 100\n"),
        ("scripts/a.py", "print(1)\n"),
    ]);
    let r = resolve(dir.path(), cfg("{}"), "scripts/a.py");
    assert_eq!(unit_ids(&r), ["unit:repository/."]);
}

#[test]
fn a_new_yaml_or_markdown_path_settles_as_an_empty_file_does() {
    let dir = cargo_workspace();
    // Linguist's heuristics end `.yml` in YAML and read empty text as Markdown; a path not
    // written yet is that empty file, so it isn't left ambiguous.
    let workflow = resolve(dir.path(), cfg(RUST), ".github/workflows/new.yml");
    assert!(!workflow.exists);
    assert_eq!(workflow.class.language.as_deref(), Some("YAML"));
    assert_eq!(workflow.dialects, ["github-workflow"]);
    let doc = resolve(dir.path(), cfg(RUST), "docs/new.md");
    assert_eq!(doc.class.language.as_deref(), Some("Markdown"));
}

#[test]
fn an_extension_matches_whatever_its_case() {
    let dir = checkout(&[("lib/X.PY", "print(1)\n")]);
    let r = resolve(dir.path(), cfg(""), "lib/X.PY");
    assert_eq!(r.class.language.as_deref(), Some("Python"));
    let r = resolve(dir.path(), cfg("prefer: {.h: C}\n"), "include/A.H");
    assert_eq!(r.class.language.as_deref(), Some("C"));
}

#[test]
fn a_glob_unit_and_a_manifest_unit_in_one_directory_are_one_record_each() {
    let dir = checkout(&[
        ("services/api/package.json", r#"{"name": "api"}"#),
        ("services/api/index.js", "1\n"),
    ]);
    let c = cfg("units:\n  globs: [{ecosystem: service, paths: [services/*]}]\n");
    let all = files(dir.path());
    let r = Resolver::with_files(dir.path(), c, &all).unwrap();
    let out = records(&r, &all);
    let mut ids: Vec<&str> = out
        .iter()
        .filter(|(k, _, _)| *k == "unit")
        .map(|(_, id, _)| id.as_str())
        .collect();
    let n = ids.len();
    ids.dedup();
    assert_eq!(n, ids.len(), "duplicate unit records: {ids:?}");
    assert!(ids.contains(&"unit:service/services/api"));
    assert!(ids.contains(&"unit:npm/services/api"));
}

#[test]
fn prefer_settles_a_new_path_before_a_heuristic_fallback() {
    let dir = checkout(&[("include/a.h", "int a;\n")]);
    // Linguist's `.h` rules fall back on C for text with no C++ or Objective-C in it.
    let r = resolve(dir.path(), cfg("{}"), "include/new.h");
    assert_eq!(r.class.language.as_deref(), Some("C"));
    assert_eq!(r.class.strategy, "heuristics");
    let r = resolve(dir.path(), cfg("prefer: {.h: C++}\n"), "include/new.h");
    assert_eq!(r.class.language.as_deref(), Some("C++"));
    assert_eq!(r.class.strategy, "prefer");
    // Saving it empty doesn't change the answer; a file with contents has them read first.
    std::fs::write(dir.path().join("include/new.h"), "").unwrap();
    let r = resolve(dir.path(), cfg("prefer: {.h: C++}\n"), "include/new.h");
    assert_eq!(r.class.language.as_deref(), Some("C++"));
    let r = resolve(dir.path(), cfg("prefer: {.h: C++}\n"), "include/a.h");
    assert_eq!(r.class.language.as_deref(), Some("C"));
}

#[test]
fn an_extension_matches_in_any_case_compound_ones_first() {
    let dir = checkout(&[
        ("syntax/Rust.tmLanguage", "<plist/>\n"),
        ("board/main.PcbDoc", "x\n"),
    ]);
    let r = resolve(dir.path(), cfg(""), "syntax/Rust.tmLanguage");
    assert_eq!(r.class.language.as_deref(), Some("XML Property List"));
    let r = resolve(dir.path(), cfg(""), "board/main.PcbDoc");
    assert_eq!(r.class.language.as_deref(), Some("Altium Designer"));
    // A compound extension matches in any case, ahead of the shorter one it ends with.
    let r = resolve(dir.path(), cfg(""), "views/page.Antlers.html");
    assert_eq!(r.class.language.as_deref(), Some("Antlers"));
}
