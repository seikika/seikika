---
title: SARIF standards
description: Turn findings from a SARIF reporting tool into a scorecard and track them in CI.
sidebar:
  label: Overview
  order: 1
---

Use `sarif` to carry results from a tool that emits Static Analysis Results Interchange Format (SARIF) 2.1.0. The package reports each file's findings and the command that produced them, so you can reproduce a result with the tool alone.

## Configure a tool

[Install Seikika 0.17.0](/start/versions/#build-a-tagged-example) and the [Runner connector](/connectors/runner/) from the [v0.17.0 source](https://github.com/seikika/seikika/tree/v0.17.0), and install Ruff 0.14.0. This example scans Python files. The final command argument expands to matching files. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/sarif@v0.17.0
    with:
      name: py-lint
      kind: PythonFile
      tool: ruff
      version: "0.14.0"
      command: [ruff, check, --output-format, sarif, --exit-zero, --, "{files}"]
      files: ["**/*.py"]
```

Give each tool a unique `name` and `kind` in the portal. Configure the command to write only SARIF to standard output. Keep the scanner's own settings in your repository.

## Verify the findings

Use `seikika report .seikika --all` from the checkout root and look for `py-lint`. Use `-o failures` to inspect failing file records with rule names and line numbers. Run the command recorded for one file to compare the result with Ruff's output.

If the scorecard has no files, check the glob and run the command with a matching path. If the tool reports a version mismatch, run `seikika doctor .seikika` to see the expected version. [Parameter reference](/packages/sarif/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.17.0/packages/sarif/tests)

## Verify coverage of enrolled files

To require a scorecard record for each enrolled file, set `expectedInventory: roster.json` under `with`. Put the roster beside your portal manifest. Each ID combines the scorecard name and a path relative to the runner root. Use an independent source such as the team's tracked-file policy to build the roster.

```json
{"subjects":["py-lint:app/main.py","py-lint:jobs/nightly job.py"]}
```

Complete inventory coverage means every enrolled file has a scorecard record. To verify that Ruff selected every enrolled file, compare the roster with `ruff check --show-files` using the same working directory, configuration and target paths as the lint run. Ruff can exclude even an explicitly passed file when its configuration enables `force-exclude`.

The [coverage rehearsal script](https://github.com/seikika/seikika/blob/v0.17.0/packages/sarif/tests/coverage.py) demonstrates a clean run, a lint regression, and an omitted scorecard record that blocks a baseline update. See the [operator CI guide](/operators/ci/#catch-a-service-that-disappears-from-a-report) for the inventory verdict and how to repair it.
