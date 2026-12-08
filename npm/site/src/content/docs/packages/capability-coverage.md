---
title: Team capability coverage
description: Compare each team's required files with the execution evidence from its chosen linters and publish the results in a portal.
sidebar:
  label: Overview
  order: 1
---

Use the capability-coverage package to see which files your team's tools evaluated. One team can use Qlty with Ruff while another runs Ruff directly. Both can satisfy a Python lint requirement. You need [Seikika 0.7](/start/install/) or later, which includes the package and the `seikika tools coverage runs` command.

## Measure a team

From the repository root, save your policy in `.seikika/capabilities.json`. For example, assign Python source files to the platform team.

```json
{"format":"seikika-capabilities/v1","requirements":[
  {"team":"platform","capability":"python-lint","files":["src/**/*.py"]}
]}
```

Collect a check-run bundle from CI for the commit you want to review. The package includes a pre-commit hook for Ruff and examples for Qlty, MegaLinter and custom producers. [Producer guide](https://github.com/seikika/seikika/tree/main/packages/capability-coverage)

```sh
seikika tools coverage runs --evidence ci/bundle.json
```

Read the evaluated and required counts for each team. Open a missing file and check the engine's exclusions or the CI job's scope. A file with a lint finding counts as evaluated. Use the engine report for the diagnostic. To gate on missing files, add `--fail-on-gap`. To inspect a file's contributing run IDs, add `--format json`.

## Show the results in a portal

Copy the package directory to `packages/capability-coverage` in your repository, and add this include to `.seikika/seikika.yaml`.

```yaml
include:
  - package: ../packages/capability-coverage
    with:
      evidenceCommand: [seikika, tools, coverage, runs, --evidence, ci/bundle.json, --format, ndjson]
```

Run `seikika report .seikika -o web --out report` from the checkout root. Open `report/index.html` and select **Team capability coverage**. The evidence lists the implementations and how many files each evaluated. An agent can read the same scorecard with `seikika report .seikika -o json`.
