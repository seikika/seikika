---
title: Front-end lint adoption
description: Score ESLint, Oxlint or Biome adoption for every front-end package in a repository or across a GitLab group, from config to measured results.
sidebar:
  label: Overview
  order: 1
---

The `frontend-lint` package scores how well each front-end package is linted. It reads the
setup and the linter's own results. Installing ESLint is not adoption: the package
asks whether a config applies and whether CI fails on errors. It also checks for a measured
result with no errors and for the organization's shared rules. A front-end package is a
`package.json` directory with a browser framework or bundler dependency. A monorepo's packages,
and a front end buried in a Python repository, are each scored on their own.

| Level | A package reaches it when |
|---|---|
| Bronze | A supported linter is installed and configured (ESLint 10 flat config by default) |
| Silver | CI runs it and fails the pipeline on errors, and a result for the current commit has no errors |
| Gold | It uses the shared config or plugin, a pre-commit hook lints, `AGENTS.md` names the lint command, and no bulk suppressions remain |

## Score your repository

From a source checkout of Seikika, install [lint-inventory](https://github.com/seikika/seikika/tree/main/npm/lint-inventory)
(Node 22 or later; not yet published to npm) so that `lint-inventory` is on your `PATH`. Then add the package to your repository's
`.seikika/seikika.yaml`. Replace the org values with your shared config, plugin and rules.

```yaml
include:
  - package: github:seikika/seikika/packages/frontend-lint@<ref>
    with:
      command: [lint-inventory, scan, ., --run]
      orgConfig: "@acme/eslint-config"
      orgPlugin: "@acme/eslint-plugin"
      orgRules: ["@acme/no-legacy-http"]
```

Install your dependencies and run `seikika report .seikika`. The **Front-end lint adoption**
scorecard lists one entity per front-end package. `--run` runs your installed ESLint once per
config directory, so the clean and current rules use a local result. Each failing rule shows its evidence, such as the CI line
allowed to fail or the rule a config turns off, and the command that fixes it. Record a baseline
with `--baseline .seikika/results.json --update` and run the same command without `--update` in
CI, so a lower level fails the pipeline.

An agent can follow the package's [raise-lint-level skill](https://github.com/seikika/seikika/blob/main/packages/frontend-lint/skills/raise-lint-level/SKILL.md):
score, fix the lowest failing rule, score again, record the gain.

## Choose where results come from

The package prefers the strongest result available and names its source in `measuredBy`.

| Source | Where it comes from | Best for |
|---|---|---|
| `ci` | The report the default-branch pipeline kept as an artifact | Fleets: the team's own CI produced it |
| `central` | A scan the platform team ran with a pinned toolchain | Projects without a published report |
| `local` | `lint-inventory scan . --run` in a checkout | A team improving its own level |
| `none` | No result | `measured` fails; clean and current are unknown |

A shared CI job that keeps `eslint-report.json` is the cheapest route to a fleet of measured results. The
[worked fleet example](/examples/frontend-lint-fleet/) ships one as a GitLab CI/CD component.

## Pick a linter policy

`linterPolicy` decides which linters count. Under `prefer-eslint`, the default, Oxlint passes every
level when it loads the org plugin through `jsPlugins`. Biome stops at silver unless a waiver
covers `org-rules`, because it cannot run ESLint plugins. `eslint-only` fails both. `any-compatible` lets Biome reach gold.
