# Task runner standard

This package is a tool in the box ([seikika-and-tools.md](../../docs/design/seikika-and-tools.md)):
`list-tasks.py` asks each runner for its own task listing and prints NDJSON records for the
`builtin:runner` connector. Taken out of the box, it is the same command with the same output.
It doesn't run tasks, and it doesn't replace the runner's validation: it reports the runner's
own `mise tasks validate` errors.

| Runner | Listing | Also read |
| --- | --- | --- |
| mise 2026.11.14 or later | `mise tasks ls --json --hidden`, `mise tasks validate --json` | `mise.toml`, for `run_windows` and `confirm`, which the listing leaves out |
| just | `just --dump --dump-format json` | `justfile`, for `[windows]` recipes, which the dump leaves out |
| Task | `task --list-all --json` | `Taskfile.yml`, for command bodies |
| npm, pnpm, Yarn, Bun | none | `package.json` `scripts` |

It also reads pull request workflows and local composite actions for check commands that have no
task, and the agent instruction files for `mise run`, `just` and `task` calls to tasks that don't
exist. The rules and what each runner's docs say behind them are in
[task-runner-standards.md](../../docs/design/task-runner-standards.md), and the choice of mise for
this repository is D01M94XJB5Q7H95Y1S8HVWW5G2P.

## Use it

Copy `list-tasks.py` from the revision you pin. It needs Python 3 with PyYAML, Git, and each
runner the repository uses on `PATH`. Give one `--stage LAYER:STAGE` for each SDLC stage that
must have a task tagged `seikika:LAYER:STAGE`.

```yaml
include:
  - package: github:seikika/seikika/packages/task-runner@<revision>
    with:
      command: [python3, tools/list-tasks.py, ., --stage, operator:validate]
```

The public guide is [Task runner standards](../../npm/site/src/content/docs/packages/task-runner.md).

## Test it

```sh
python3 packages/task-runner/tests/test_list_tasks.py
seikika test packages/task-runner/tests
```

`tests/fixtures/task-runner.ndjson` is the adapter's output for `tests/repository`, recorded with
mise 2026.11.14, just 1.59.0 and Task 3.55.0. After changing `tests/repository`, regenerate it with
the command in `tests/seikika.yaml` and review the diff. The Seikika-for-Seikika portal replays
the same records as `.seikika/fixtures/maintainer-task-runner.ndjson`; copy the file there too.
