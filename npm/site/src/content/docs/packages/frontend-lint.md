---
title: Front-end lint adoption
description: Score ESLint, Oxlint or Biome adoption for every front-end package in a repository or across a GitLab group, from config to measured results.
sidebar:
  label: Overview
  order: 1
---

The `frontend-lint` package scores how well each front-end package is linted. Installing ESLint is
not adoption: the package asks whether a config applies and whether CI fails on errors. It also
checks for a measured result with no errors and for the organization's shared rules. A front-end
package is a `package.json` directory with a browser framework or bundler dependency. A monorepo's
packages, and a front end buried in a Python repository, are each scored on their own.

| Level | A package reaches it when |
|---|---|
| Bronze | A supported linter is installed and configured (ESLint 10 flat config by default) |
| Silver | CI runs it and fails the pipeline on errors, and a result for the current commit has no errors |
| Gold | It uses the shared rules, a pre-commit hook lints, `AGENTS.md` names the lint command, and no bulk suppressions remain |

The package installs nothing. Each fact comes from the tool that owns it, through connectors
built into Seikika:

| Fact | In your repository | Across a GitLab group |
|---|---|---|
| Packages and setup files | workspace connector | gitlab connector, from each project's default branch |
| The linter's result | runner: your ESLint's JSON report | the report the default-branch pipeline kept as an artifact |
| Rules switched on | runner: your ESLint's `--print-config` | the printed configuration the job kept |
| Whether CI blocks | unknown | GitLab's `allow_failure` and job status |

What no source states stays unknown rather than guessed. CI on Jenkins leaves `blocks-ci` unknown,
and a job that keeps no printed configuration leaves `org-rules` unknown.

## Score your repository

You need a Seikika CLI built from a source checkout at `main`: the connectors' `units` options
are not in a release yet. Add two connectors and the package to your repository's
`.seikika/seikika.yaml`, and replace the org values with your shared config, plugin and rules.
The [team portal in the fleet example](https://github.com/seikika/seikika/blob/main/examples/frontend-lint-fleet/team-portal/seikika.yaml)
is a complete file, with the hook and agent-instruction files to read.

```yaml
connectors:
  - name: lint-files
    package: builtin:workspace
    runtime: in-image
    config:
      root: .
      repo: true
      units: [package.json]
      packages: ["**/package.json"]
      files: ["**/eslint.config.*", "**/eslint-suppressions.json", .husky/pre-commit, "**/AGENTS.md"]
      counts:
        lint: eslint|lint-staged|(npm|pnpm|yarn) (run )?lint
        suppressions: '"count"'
    records: [repo, package-json, file]
  - name: lint
    package: builtin:runner
    runtime: in-image
    config:
      root: .
      jobs:
        - {name: eslint, command: [npx, --no, --, eslint, ., --format, json], parse: eslint, units: [package.json]}
        - {name: print-config, command: [npx, --no, --, eslint, --print-config, "{unit}/index.js"], parse: print-config, per: unit, units: [package.json]}
    records: [eslint, print-config]
include:
  - package: github:seikika/seikika/packages/frontend-lint@<ref>
    with:
      project: acme/web/checkout
      orgConfig: "@acme/eslint-config"
      orgPlugin: "@acme/eslint-plugin"
      orgRules: ["@acme/no-legacy-http"]
```

Keep the `--` after `npx --no`: without it, npm reads `--print-config` as its own option. Set
`project` to the path your forge gives the repository, so your entity ids match the fleet
report's.

Install your dependencies and run `seikika report .seikika` from the repository root. The
**Front-end lint adoption** scorecard lists one entity per front-end package, such as
`unit:acme/web/checkout:.`. Each failing rule shows its evidence, such as the errors per file or a
shared rule your config turns off, and the command that fixes it. `blocks-ci` is unknown here,
because only your forge knows whether the job may fail. Record a baseline with
`--baseline .seikika/results.json --update` and run the same command without `--update` in CI,
so a lower level fails the pipeline.

An agent can follow the package's [raise-lint-level skill](https://github.com/seikika/seikika/blob/main/packages/frontend-lint/skills/raise-lint-level/SKILL.md):
score, fix the lowest failing rule, score again, record the gain.

## Score a GitLab group

Declare the gitlab connector with a `repository` section, which reads each project's tree and
the artifacts its latest default-branch pipeline kept. Set the package's `source`, `results`,
`projectRecord`, `resultRecord` and `configRecord` parameters to the gitlab connector's records.
The [package's test portal](https://github.com/seikika/seikika/blob/main/packages/frontend-lint/tests/seikika.yaml)
is a complete example. The token needs `read_api` on the group.

A shared CI job that keeps `eslint-report.json` and one `--print-config` per package is the
cheapest route to a fleet of measured results. The [worked fleet example](/examples/frontend-lint-fleet/)
ships one as a GitLab CI/CD component.

## Pick a linter policy

`linterPolicy` decides which linters count. Under `prefer-eslint`, the default, Oxlint passes every
level when it loads the org plugin through `jsPlugins`. Biome stops at silver unless a waiver
covers `org-rules`, because it cannot run ESLint plugins. `eslint-only` fails both. `any-compatible` lets Biome reach gold.
