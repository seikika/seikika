---
date: 2026-12-06
---

# Task runner package and mise tasks in this repository


R1, R2 and R4 from [task-runners.md](../design/task-runners.md) and T1, T4 and T5 from
[task-runner-standards.md](../design/task-runner-standards.md) (D01M94XJB5Q7H95Y1S8HVWW5G2P), built
and run on Linux in a cloud session: mise 2026.11.14 (this repository's `min_version`), just 1.59.0,
Task 3.55.0 and ruff 0.14.0, with `MISE_TASK_RUN_AUTO_INSTALL=false` and `MISE_OFFLINE=1`. Nothing
ran on Windows, and CI's own run waits for the pull request.

## The tasks

`mise.toml` has 45 tasks, each with a description and a `seikika:<layer>:<stage>` tag.
`mise tasks validate` passes for all 45.

| Command | Result |
|---|---|
| `mise run check` (task definitions, YAML, decision ids, research log, module boundaries, `cargo fmt`) | exit 0, 1.7 s; the first run failed on two YAML files this change had left unformatted |
| `mise run seikika:check` | 244 passed, 0 failed |
| `mise run check:parity` | exit 0, 32 s (includes the `build:rust` dependency) |
| `mise run check:reference:schemas`, `check:reference:outputs`, `check:reference:authz` | 0 assertions failed; 16/16 checks and 3/3 ListObjects. `outputs` needs the reference requirements, which CI installs and the bare system Python here lacked (`No module named 'celpy'`) |
| `mise run acceptance:m5` | all checks passed |
| `mise run lint:rust` | exit 0 |
| `mise run test:task-runner` | 17 unit tests pass |
| `cargo test --locked`, with OpenFGA | 94 test binaries pass |

`shfmt -i 2 -ci -d tests/shell` lists the same four `.bats` files as the old `tests/shell/*.bats`
glob (`shfmt -f tests/shell`), so `check:shell` needs no shell glob.

## The package on its own fixture and on this repository

`seikika test packages/task-runner/tests`: 19 passed, 0 failed. The fixture is `list-tasks.py`'s
output for `packages/task-runner/tests/repository`, regenerated after formatting and byte-identical.
`pnpm --silent verify:package task-runner` passed all five stages (manifest, validate, fixtures,
site build, browser) once the site's generated data was built; that needed the
`wasm32-unknown-unknown` target, which this session lacked.

On this repository, as `maintainer-task-runner`:

| Prediction (task-runner-standards.md §6) | Result |
|---|---|
| Runner at bronze | Bronze |
| `ci-calls-tasks` fails | Fails: 150 inline check commands before CI moved its single-command steps to `mise run`, 129 after |
| `one-entry-point` fails | Passes: `undelegated` is empty |
| `stage-tasks` fails | Passes for the nine stages listed |
| `locked` fails | Fails: no `mise.lock`; mise's version lists were unreachable from this session |

Five tasks stay at bronze on `portable` because they run shell scripts: `acceptance:m2`–`m5` and
`check:generated`. The other 40 reach gold.

## What the first report caught

The S4S ratchet failed the first report with the package included, for four reasons:

| Finding | Fix |
|---|---|
| `meta-scorecard`, `meta-kind`, `meta-field`: no S4S fixture or test reached the new kinds | The package's fixture and its 19 assertions, renamed, in `.seikika/fixtures/maintainer-task-runner.ndjson` and `.seikika/tests/standards.test.yaml` |
| `maintainer-agent-doc` and `maintainer-package` scored the fixture repository's `AGENTS.md` and `package.json` | `packages/*/tests/repository/**` excluded from the `workspace` and `maintainer` connectors |
| An `operator/test` assessment's `AGENTS.md` citation stopped being a unique file name | The fixture's agent file is `GEMINI.md`, which the adapter also reads |
| `checks-run-in-ci` lost `cargo clippy` and `python scripts` once CI called tasks | `mise run <task>` in a workflow now counts as running the task's commands and dependencies (T5) |

The baseline update with scorecard, osv-scanner and ruff 0.14.0 on `PATH` added 477 lines to
`.seikika/results.json` and removed none; the ratchet then passed.
