//! Exercise compilation and drift through the public CLI.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const RECIPE: &str = ".seikika/writing-skill.json";
const GUIDE: &str = "npm/site/src/content/docs/maintainers/writing.md";
const CARD: &str = ".seikika/standards/site.yaml";
const PORTAL: &str = ".seikika/writing/seikika.yaml";
const INSTALLED: &str = ".agents/skills/write-seikika-docs/SKILL.md";

#[test]
fn published_preflight_uses_the_standard_subject_in_every_format() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (card, portal, args) in [
        ("module-size", "packages/file-size/tests", &["PATH"][..]),
        (
            "pnpm-workspace",
            "packages/pnpm-expo/tests",
            &["--entity", "ENTITY"][..],
        ),
    ] {
        let render = |format| {
            let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
                .current_dir(&root)
                .args([
                    "skills", "publish", card, "--portal", portal, "--format", format,
                ])
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        };
        let mut command = vec!["seikika", "skills", "preflight"];
        command.extend_from_slice(args);
        command.extend_from_slice(&["--portal", portal]);
        let index: serde_json::Value = serde_json::from_str(&render("json")).unwrap();
        assert_eq!(index["preflightCommand"], serde_json::json!(command));
        if card == "module-size" {
            assert_eq!(index["id"], "file-size/within-limit");
            assert_eq!(index["rules"][0]["check"], "entity.lines <= 800");
        }
        let snippet = format!(
            "```sh\n{} '{}'\n```",
            command[..command.len() - 1].join(" "),
            portal
        );
        for format in ["reference", "skill"] {
            let markdown = render(format);
            assert!(markdown.contains(&snippet), "{markdown}");
            assert_eq!(markdown.matches("seikika skills preflight ").count(), 1);
        }
    }
}

fn compile(root: &Path, args: &[&str], status: i32) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(root)
        .args(["skills", "compile", RECIPE])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    output
}

#[test]
fn compilation_preserves_the_last_valid_skill_and_detects_policy_drift() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [RECIPE, GUIDE, CARD, PORTAL, ".seikika/writing-rubric.yaml"] {
        let dest = root.join(name);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(source.join(name), dest).unwrap();
    }

    let check = ["--check", INSTALLED];
    let install = ["--out-dir", ".agents/skills"];
    compile(root, &check, 1);
    let original = compile(root, &[], 0).stdout;
    let rendered = std::str::from_utf8(&original).unwrap();
    for expected in [
        "Scorecard owner `group:maintainers`",
        "Track `docs`",
        "Passes when `entity.title.size() >= 3`",
        "Why: An untitled page",
        "On failure: Set a top-level",
        "https://starlight.astro.build/reference/frontmatter/",
    ] {
        assert!(rendered.contains(expected), "{expected}");
    }
    compile(root, &install, 0);
    compile(root, &check, 0);
    assert_eq!(fs::read(root.join(INSTALLED)).unwrap(), original);

    let rubric_path = root.join(".seikika/writing-rubric.yaml");
    let rubric = fs::read_to_string(&rubric_path).unwrap();
    fs::write(&rubric_path, rubric.replace("audience-fit", "reader-fit")).unwrap();
    compile(root, &check, 1);
    fs::write(&rubric_path, rubric).unwrap();

    let recipe_path = root.join(RECIPE);
    let recipe = fs::read_to_string(&recipe_path).unwrap();
    let mut unbound: serde_json::Value = serde_json::from_str(&recipe).unwrap();
    unbound.as_object_mut().unwrap().remove("rubric");
    fs::write(&recipe_path, unbound.to_string()).unwrap();
    let body = String::from_utf8(compile(root, &[], 0).stdout).unwrap();
    assert!(!body.contains("seikika assess brief"));
    unbound["rubric"] = serde_json::json!("no-such-rubric");
    fs::write(&recipe_path, unbound.to_string()).unwrap();
    assert!(String::from_utf8_lossy(&compile(root, &install, 2).stderr).contains("no rubric"));
    fs::write(&recipe_path, recipe).unwrap();

    let card = fs::read_to_string(root.join(CARD)).unwrap();
    fs::write(root.join(CARD), card.replace("size() >= 3", "size() >= 4")).unwrap();
    compile(root, &check, 1);
    let guide = fs::read_to_string(root.join(GUIDE)).unwrap();
    let duplicate = format!("{guide}\n## Review a change\nSecond procedure.");
    fs::write(root.join(GUIDE), duplicate).unwrap();
    let error = compile(root, &install, 2);
    assert!(String::from_utf8_lossy(&error.stderr).contains("ambiguous"));
    assert_eq!(fs::read(root.join(INSTALLED)).unwrap(), original);
    fs::write(
        root.join(GUIDE),
        guide.replace("## Review a change", "## New title"),
    )
    .unwrap();
    let error = compile(root, &install, 2);
    assert!(String::from_utf8_lossy(&error.stderr).contains("missing guide heading"));
}

/// The review-rule format renders the same sources as a reviewer's checklist: tool-enforced rules
/// to leave alone, then each rubric criterion with its examples, then the guide sections.
#[test]
fn a_review_rule_lists_enforced_rules_then_judged_criteria() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [RECIPE, GUIDE, CARD, PORTAL, ".seikika/writing-rubric.yaml"] {
        let dest = root.join(name);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(source.join(name), dest).unwrap();
    }
    let format = ["--format", "review-rule"];
    let installed = ".opencodereview/rules/write-seikika-docs.md";
    let body = String::from_utf8(compile(root, &format, 0).stdout).unwrap();
    let order = [
        "# ",
        "--format review-rule` from scorecard",
        "## Enforced by tools: do not comment on these",
        "passes when `entity.title.size() >= 3`",
        "## Review criteria",
        "A failed criterion blocks the change; mark any other comment as a suggestion.",
        "### audience-fit",
        "- Passes: ",
        "- Fails: ",
        "## Review a change",
    ];
    let mut at = 0;
    for expected in order {
        let found = body[at..].find(expected);
        assert!(found.is_some(), "{expected} after byte {at}:\n{body}");
        at += found.unwrap();
    }
    assert!(
        !body.starts_with("---"),
        "a review rule has no skill front matter"
    );

    let check = [&format[..], &["--check", installed]].concat();
    compile(root, &check, 1);
    compile(
        root,
        &[&format[..], &["--out-dir", ".opencodereview/rules"]].concat(),
        0,
    );
    compile(root, &check, 0);
    assert_eq!(fs::read_to_string(root.join(installed)).unwrap(), body);
    // A skill's path is not a review rule's: --check names the file it compares.
    compile(root, &[&format[..], &["--check", INSTALLED]].concat(), 2);
}

/// seikika skills preflight must work before the file or a connector binary exists.
#[test]
fn preflight_identifies_a_prospective_page_and_its_review_scope() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = "npm/site/src/content/docs/operators/proposed-preflight-test.md";
    assert!(!root.join(path).exists());
    let run = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .current_dir(root)
        .env("SEIKIKA_CONNECTORS_DIR", "/no-installed-connectors")
        .args(["skills", "preflight", path, "--portal", PORTAL])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(plan["existing"], false);
    assert!(plan["snapshot"].is_null());
    assert!(
        plan["scorecards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|card| card["name"] == "maintainer-site" && card["state"] == "applies")
    );
    assert!(
        plan["rubrics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|rubric| rubric["name"] == "writing-quality" && rubric["state"] == "outside")
    );
}

#[test]
fn preflight_explains_its_single_subject_on_excess_paths_and_help() {
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .args(["skills", "preflight"])
            .args(args)
            .output()
            .unwrap()
    };
    assert_eq!(cli(&[]).status.code(), Some(2));
    assert_eq!(
        cli(&["one.md", "--entity", "doc:one"]).status.code(),
        Some(2)
    );
    let extra = cli(&["one.md", "two.md"]);
    assert_eq!(extra.status.code(), Some(2));
    let diagnostic = String::from_utf8(extra.stderr).unwrap();
    assert!(diagnostic.contains("two.md"), "{diagnostic}");
    assert!(
        diagnostic.contains("ONE_FILE") && diagnostic.contains("--entity"),
        "{diagnostic}"
    );

    let help = cli(&["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("Run once per file"), "{help}");
}

/// Two runners whose jobs cannot run: `broken` only adds facts to a kind without paths, `owner`
/// can put a subject at a path. Each comes with its kind, so a portal can hold either or both.
const BROKEN: (&str, &str) = (
    r#"
  - name: broken
    package: builtin:runner
    runtime: in-image
    config: {name: broken, jobs: [{name: thing, command: [/nonexistent/broken-tool], parse: ndjson, kinds: [thing]}]}
    records: [thing]"#,
    r#"
  - name: Thing
    identityFrom: [connector:broken]
    fields: {title: {type: string}}
    sources: {default: [connector:broken]}
    map: [{from: broken/thing, id: "'thing:' + record.name", set: "{'title': record.name}"}]"#,
);
const OWNER: (&str, &str) = (
    r#"
  - name: owner
    package: builtin:runner
    runtime: in-image
    config: {name: owner, jobs: [{name: script, command: [/nonexistent/owner-tool], parse: ndjson, kinds: [script]}]}
    records: [script]"#,
    r#"
  - name: Script
    identityFrom: [connector:owner]
    fields: {path: {type: string}}
    sources: {default: [connector:owner]}
    map: [{from: owner/script, id: "'script:' + record.path", set: "{'path': record.path}"}]"#,
);
/// `owner` names paths but `namer` decides which of its subjects exist.
const NAMED: (&str, &str) = (
    r#"
  - name: owner
    package: builtin:runner
    runtime: in-image
    config: {name: owner, jobs: [{name: script, command: ["true"], parse: ndjson, kinds: [script]}]}
    records: [script]
  - name: namer
    package: builtin:runner
    runtime: in-image
    config: {name: namer, jobs: [{name: name, command: [/nonexistent/namer-tool], parse: ndjson, kinds: [name]}]}
    records: [name]"#,
    r#"
  - name: Script
    identityFrom: [connector:namer]
    fields: {path: {type: string}, title: {type: string}}
    sources: {default: [connector:namer, connector:owner], fields: {path: [connector:owner]}}
    map:
      - {from: owner/script, id: "'script:' + record.path", set: "{'path': record.path}"}
      - {from: namer/name, id: "'script:' + record.path", set: "{'title': record.title}"}"#,
);

fn collect_portal(parts: &[(&str, &str)]) -> String {
    let (connectors, kinds): (Vec<&str>, Vec<&str>) = parts.iter().copied().unzip();
    format!(
        "apiVersion: seikika.com/v1alpha1\nportal: {{name: demo, title: Demo, owner: group:maintainers, seikika: \"0.1\"}}\nconnectors:{}\nkinds:{}\n",
        connectors.concat(),
        kinds.concat()
    )
}

/// Preflight collects only the connectors that can change a path's answer (collect.rs): a broken
/// connector elsewhere neither delays nor breaks the lookup, and one that owns paths still runs.
#[test]
fn preflight_runs_only_the_connectors_that_can_change_the_answer() {
    let root =
        std::env::temp_dir().join(format!("seikika-preflight-collect-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let portal = root.join(".seikika/seikika.yaml");
    fs::create_dir_all(portal.parent().unwrap()).unwrap();
    fs::write(root.join("notes.txt"), "a file\n").unwrap();
    let preflight = |parts: &[(&str, &str)]| -> (bool, String, String) {
        fs::write(&portal, collect_portal(parts)).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_seikika"))
            .current_dir(&root)
            .args(["skills", "preflight", "notes.txt", "--portal", ".seikika"])
            .output()
            .unwrap();
        (
            run.status.success(),
            String::from_utf8_lossy(&run.stdout).into_owned(),
            String::from_utf8_lossy(&run.stderr).into_owned(),
        )
    };

    // `broken`'s Thing has no path, so it does not run and the lookup answers.
    let (ok, stdout, stderr) = preflight(&[BROKEN]);
    assert!(ok, "{stderr}");
    assert!(!stderr.contains("broken"), "{stderr}");
    let plan: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(plan["existing"], true);
    let collected = plan["collectedConnectors"].as_array().unwrap();
    assert!(
        !collected.contains(&serde_json::json!("broken")),
        "{collected:?}"
    );

    // `owner` can name the file, so it runs, and its failure is reported, not hidden.
    let (ok, _, stderr) = preflight(&[BROKEN, OWNER]);
    assert!(!ok, "{stderr}");
    assert!(stderr.contains("connector owner"), "{stderr}");
    assert!(!stderr.contains("connector broken"), "{stderr}");

    // A subject exists only once its identity source reports it, so `namer` runs with `owner`.
    let (ok, _, stderr) = preflight(&[BROKEN, NAMED]);
    assert!(!ok, "{stderr}");
    assert!(stderr.contains("connector namer"), "{stderr}");
    let _ = fs::remove_dir_all(&root);
}
