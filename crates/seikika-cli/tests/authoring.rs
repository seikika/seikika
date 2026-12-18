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
        r"Passes when `entity.title.size() >= 3 && entity.title.matches(r'[\p{L}\p{N}]')`",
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
        r"passes when `entity.title.size() >= 3 && entity.title.matches(r'[\p{L}\p{N}]')`",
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

#[cfg(unix)]
#[test]
fn saved_file_preflight_collects_path_and_related_evidence_without_an_unrelated_runner() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("saved.ts"), "export const saved = true;").unwrap();
    fs::write(
        root.join("seikika.yaml"),
        r#"
apiVersion: seikika.com/v1alpha1
portal: {name: scoped, owner: group:owners, seikika: '>=0.1'}
connectors:
  - name: source
    package: builtin:runner
    runtime: in-image
    config: {probe: source}
    records: [source, shadow]
  - name: evidence
    package: builtin:runner
    runtime: in-image
    config: {probe: evidence}
    records: [evidence]
  - name: related
    package: builtin:runner
    runtime: in-image
    config: {probe: related}
    records: [related]
  - name: broken
    package: builtin:runner
    runtime: in-image
    config: {probe: broken}
    records: [broken]
  - name: docs
    package: builtin:workspace
    runtime: in-image
    config: {docs: ['docs/**/*.md']}
    records: [doc]
kinds:
  - name: File
    identityFrom: [connector:evidence]
    sources: {default: [connector:source, connector:evidence]}
    fields:
      path: {type: string}
      checked: {type: boolean}
      reviewed: {type: boolean, computed: 'inbound.inspects.size() > 0'}
    map:
      - {from: source/source, id: "'file:a'", set: "{'path': record.filename}"}
      - {from: evidence/evidence, id: "'file:a'", set: "{'checked': record.ok}"}
  - name: Review
    identityFrom: [connector:related]
    sources: {default: [connector:related]}
    fields: {}
    relations: {inspects: {to: File}, summarizes: {to: Summary}}
    map:
      - from: related/related
        id: "'review:a'"
        set: '{}'
        relations: {inspects: "['file:a']", summarizes: "['summary:a']"}
  - name: Summary
    identityFrom: [connector:broken]
    sources: {default: [connector:broken]}
    fields: {count: {type: integer}}
    map:
      - {from: broken/broken, id: "'summary:a'", set: record}
      - {from: source/shadow, id: "'summary:a'", set: record}
  - name: Doc
    identityFrom: [connector:docs]
    sources: {default: [connector:docs]}
    fields: {path: {type: string}}
    map:
      - {from: docs/doc, id: "'doc:' + record.path", set: record}
scorecards:
  - name: file-review
    kind: File
    owner: group:owners
    levels: [checked]
    appliesTo: entity.checked && entity.reviewed
    rules:
      - {name: evidence-is-available, level: checked, check: entity.checked}
"#,
    )
    .unwrap();
    let connector = root.join("seikika-connector-runner");
    fs::write(&connector, r#"#!/bin/sh
set -eu
case "$SEIKIKA_CONNECTOR_CONFIG" in
  *'"probe":"source"'*) kind=source; data='{"filename":"saved.ts"}' ;;
  *'"probe":"evidence"'*) kind=evidence; data='{"ok":true}' ;;
  *'"probe":"related"'*) kind=related; data='{}' ;;
  *) echo broken >> collected; exit 42 ;;
esac
printf '%s\n' "$kind" >> collected
printf '%s\n' '{"type":"register","connector":"runner","version":"1","instance":"test","capabilities":{}}'
read -r command
case "$command" in *'"shadow"'*) exit 43 ;; esac
printf '{"type":"record","kind":"%s","externalId":"%s:row","data":%s}\n' "$kind" "$kind" "$data"
printf '{"type":"snapshot_complete","kind":"%s","command_id":"cmd_report"}\n' "$kind"
printf '%s\n' '{"type":"complete","status":"succeeded","command_id":"cmd_report"}'
"#).unwrap();
    fs::set_permissions(&connector, fs::Permissions::from_mode(0o755)).unwrap();
    let workspace = root.join("seikika-connector-workspace");
    fs::write(&workspace, "#!/bin/sh\nexit 44\n").unwrap();
    fs::set_permissions(&workspace, fs::Permissions::from_mode(0o755)).unwrap();

    let preflight = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_seikika"))
            .current_dir(root)
            .env("SEIKIKA_CONNECTORS_DIR", root)
            .args(["skills", "preflight", "saved.ts", "--portal", "."])
            .args(args)
            .output()
            .unwrap()
    };
    let run = preflight(&[]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(
        result["collectedConnectors"],
        serde_json::json!(["evidence", "related", "source"])
    );
    assert_eq!(result["scorecards"][0]["entity"], "file:a");
    assert_eq!(result["scorecards"][0]["state"], "applies");
    let calls = fs::read_to_string(root.join("collected")).unwrap();
    assert_eq!(calls.lines().next(), Some("source"));
    assert_eq!(calls.lines().count(), 3, "{calls}");

    fs::write(&connector, "#!/bin/sh\nexit 41\n").unwrap();
    let failed = preflight(&["--skip", "broken"]);
    assert_eq!(failed.status.code(), Some(2));
    let diagnostic = String::from_utf8_lossy(&failed.stderr);
    assert!(diagnostic.contains("connector source"), "{diagnostic}");
    assert!(
        diagnostic.contains("--skip 'broken,source'"),
        "{diagnostic}"
    );
    let retry = preflight(&["--skip", "broken,source"]);
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    let partial: serde_json::Value = serde_json::from_slice(&retry.stdout).unwrap();
    assert_eq!(partial["collectedConnectors"], serde_json::json!([]));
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
