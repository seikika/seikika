# lint-inventory

`lint-inventory` reports how JavaScript linting is set up and what it last found. It covers a
single checkout or a mirrored fleet of repositories, and prints one record per `package.json`
directory. It is a standalone tool and takes no policy: it reports facts, and a consumer such as
Seikika's [frontend-lint package](../../packages/frontend-lint/README.md) decides what they mean.

```sh
lint-inventory scan .                     # this checkout, configuration only
lint-inventory scan . --run               # also run the installed ESLint, per config directory
lint-inventory scan fleet/ --fleet        # every project under fleet/ that has a .fleet.json
lint-inventory scan . --format json       # one JSON array instead of NDJSON
```

Node 22 or later; no dependencies. It runs only with `--run`, and then only the ESLint binary
the checkout installed.

## What it reads

| Fact | From |
| --- | --- |
| Front-end or not | Browser framework and bundler dependencies in `package.json` |
| Linter, version, config | ESLint (flat or eslintrc), Oxlint, Biome dependencies and config files, nearest first |
| Shared config and rules | Imports and `extends` in the config; rules set on or off |
| CI | `.gitlab-ci.yml` (including `allow_failure` and CI/CD component includes), `Jenkinsfile`, GitHub workflows (`continue-on-error`); monorepo filters and `cd` |
| Hooks | husky, lefthook, pre-commit, simple-git-hooks, and whether they run the linter |
| Agent instructions | `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.cursorrules`, Copilot instructions, and whether they name the lint command |
| Suppressions | `eslint-suppressions.json` counts per rule; `eslint-disable` comments in results |
| Measured result | ESLint JSON, SARIF, Oxlint JSON or GitLab Code Quality, attributed to the deepest unit |

The project path comes from `CI_PROJECT_PATH`, `GITHUB_REPOSITORY` or the `origin` remote. Ids
are therefore the same in a checkout and in a fleet mirror of it: `unit:<project>:<dir>`.

## Fleet mode

Each project directory carries `.fleet.json` (`id`, `path`, `revision`, `status`, `error`, `artifactError`,
`artifacts`, optional `central`), written by a mirror such as
[mirror.py](../../examples/frontend-lint-fleet/tools/mirror.py). An artifact's `revision` is
the commit its pipeline ran on, so a report older than the default branch is marked not current.
A project with status `empty` or `error` yields only its project record.

## Test

```sh
pnpm --filter @seikika/lint-inventory test
```
