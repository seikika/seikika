---
title: Worked example — Find why a front-end package is stuck at bronze
description: "A platform engineer replays eleven small GitLab projects and reads the evidence behind each lint level."
sidebar:
  label: Worked example
  order: 3
---

A front-end platform engineer wants to know why some packages stop at bronze while others reach
gold. The package's test fleet has eleven small GitLab projects, each built to sit at one edge of a
rule. The projects include an installed but unconfigured ESLint, an ESLint 8 eslintrc config, an
ESLint version that cannot be read, a CI job allowed to fail, a Biome project, a monorepo, an empty
project and one the reading token cannot open. The fixture is the gitlab connector's own reading
of those projects, through a fake GitLab API that serves them.

## Replay the fixture

Use a CLI built from a Seikika source checkout at `main` and run from its root. The first command
checks fourteen assertions about the levels. The second builds a report from the same records.

```sh
seikika test packages/frontend-lint/tests
seikika report packages/frontend-lint/tests --fixtures -o html --out frontend-lint-report.html
```

## Inspect the result

Open the report and select `unit:t/rules-off:.` in the catalog. It stays at bronze for several
reasons. GitLab says its lint job is allowed to fail, so `blocks-ci` fails. The pipeline ran on an
older commit, so `measured-current` fails. The report the job kept has one `no-undef` error, and
the configuration the job printed turns off `@acme/no-legacy-http`. It also holds two
bulk-suppressed violations in `eslint-suppressions.json`.

![The rules-off package's scorecard: its lint job's report is marked allowed to fail, one no-undef error in src/a.jsx is measured, and the report is for an older commit.](/packages/screens/frontend-lint.png)

Compare `unit:t/biome:.`: Biome blocks CI and its empty Code Quality report counts as a clean
result, so it reaches silver. It fails only `org-rules`, which Biome cannot run. Run the same fleet under the other two linter
policies to see what changes:

```sh
seikika test packages/frontend-lint/tests/eslint-only
seikika test packages/frontend-lint/tests/any-compatible
```

For fifteen projects across a GitLab group, with real ESLint, Oxlint and Biome reports, see the
[front-end lint fleet example](/examples/frontend-lint-fleet/).

[Package overview](/packages/frontend-lint/) · [Parameter reference](/packages/frontend-lint/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/main/packages/frontend-lint/tests)
