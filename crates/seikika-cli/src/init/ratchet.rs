//! Scaffold a repository check around an existing tool that prints SARIF.

use super::{DEFAULT_NAME, DEFAULT_OWNER, Draft, InputType, check_destination, write_new};
use serde_json::json;
use std::{fs, path::Path};

const WORKFLOW_PATH: &str = ".github/workflows/seikika-ratchet.yml";
const WORKFLOW: &str = r#"name: Seikika ratchet
on:
  pull_request:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  ratchet:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803 # v6.1.0
        with:
          persist-credentials: false
      # Install the existing check's pinned tools here if it needs them.
      - uses: seikika/seikika/actions/setup@bf6a1b658bb91f241ffe30c7c5f962ba90cd28e6 # v0.10.0
        with:
          seikika-version: "0.10.0"
      - uses: seikika/seikika/actions/ratchet@bf6a1b658bb91f241ffe30c7c5f962ba90cd28e6 # v0.10.0
"#;

const CONNECTOR: &str = r#"
name: runner
description: Run an existing check that prints SARIF.
config:
  root: .
  jobs: [{name: lint, command: [], parse: sarif, kinds: [lint]}]
records: [lint]
kinds:
  - name: LintFile
    description: A file reported by the existing check.
    identityFrom: [connector:runner]
    fields:
      path: {type: string}
      findings: {type: list, items: object}
      command: {type: string}
    sources: {default: [connector:runner]}
    map:
      - from: runner/lint
        id: "'lint:' + record.path"
        set: "{'path': record.path, 'findings': record.findings, 'command': record.command}"
scorecards:
  - name: lint
    title: Existing lint check
    kind: LintFile
    levels: [clean]
    ratchet: {newEntitiesAtLeast: clean}
    rules:
      - name: no-findings
        level: clean
        dataFrom: runner
        check: entity.findings.all(f, f.suppressed)
        evidence: >-
          entity.findings.filter(f, !f.suppressed).map(f,
            'at line ' + string(f.line) + ': ' + f.ruleId + ' ' + f.message)
        fix: Run the existing check and fix the new finding.
"#;

pub(super) fn create(path: &Path, input: &str) -> Result<(), Box<dyn std::error::Error>> {
    if path != Path::new(".seikika") {
        return Err("--ratchet-sarif uses .seikika; run it from the repository root".into());
    }
    let command = InputType::StringList.parse(input)?;
    let workflow = Path::new(WORKFLOW_PATH);
    if workflow.symlink_metadata().is_ok() {
        return Err(
            format!("{WORKFLOW_PATH} already exists; review it before initializing").into(),
        );
    }
    let mut draft = Draft::new(json!(DEFAULT_NAME), json!(DEFAULT_OWNER));
    draft.portal["seikika"] = json!("0.10");
    draft.add_connector(
        &serde_norway::from_str(CONNECTOR)?,
        [("/jobs/0/command".to_owned(), command)]
            .into_iter()
            .collect(),
    );
    let manifest = path.join("seikika.yaml");
    let text = draft.render(&manifest)?;
    check_destination(path)?;
    write_new(path, &manifest, &text)?;
    if let Err(e) = write_new(workflow.parent().unwrap(), workflow, WORKFLOW) {
        if fs::read_to_string(&manifest).as_deref().ok() == Some(text.as_str()) {
            fs::remove_file(&manifest)?;
        }
        return Err(format!("{WORKFLOW_PATH}: {e}").into());
    }
    print_steps(&manifest);
    Ok(())
}

fn print_steps(manifest: &Path) {
    println!("Created {} and {WORKFLOW_PATH}", manifest.display());
    println!("Use Seikika 0.10.0 locally to match CI. Put these binaries on PATH:");
    println!("  seikika, seikika-connector-runner, seikika-connector-assessments");
    println!("  https://seikika.com/start/install/");
    println!("Install your check's tools locally and in the workflow before the ratchet step.");
    println!("Set the workflow's push branch to your default branch if it differs from main.");
    println!("Then run: seikika report .seikika --baseline .seikika/results.json --update");
    println!("Review and commit the baseline, manifest and workflow.");
}
