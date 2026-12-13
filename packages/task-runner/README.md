# Task runner standard

[Inspect the tasks exposed by a project](https://seikika.com/packages/task-runner/).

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

It also reads the workflows that check pull requests, and the local composite actions they use, for
check commands that have no task. Post-merge workflows (`pull_request: {types: [closed]}`), jobs
and steps whose `if:` requires another event, steps in a directory outside the checkout (a consumer
repository a job sets up), scripts run from a second checkout at another commit, and lines inside a
quoted argument (a script passed to a container) are left out: no contributor runs them before
pushing, or this checkout's runner cannot list them. It reads the agent instruction files for
`mise run`, `just` and `task` calls to tasks that don't exist. The rules and what each runner's docs say behind them are in
[task-runner-standards.md](../../docs/design/task-runner-standards.md), and the choice of mise for
this repository is D01M94XJB5Q7H95Y1S8HVWW5G2P.

## Use it

It needs Python 3 with PyYAML, Git, and each runner the repository uses on `PATH`. Seikika runs
the adapter from the package's own directory, so there is nothing to copy. List each SDLC stage
that must have a task tagged `seikika:LAYER:STAGE` under `stages`:

```yaml
include:
  - package: github:seikika/seikika/packages/task-runner@<revision>
    with:
      stages: [maintainer:test, operator:validate]
```

Every parameter is optional. `root` (default `.`) is the checkout to read, relative to where
Seikika runs. To see the records, run the adapter alone from your checkout, with SEIKIKA set to
a clone of the Seikika source at the pinned revision:
`python3 "$SEIKIKA/packages/task-runner/list-tasks.py" . --stage operator:validate`.

The public guide is [Task runner standards](../../npm/site/src/content/docs/packages/task-runner.md).

## Limits and compatibility

- The listing needs each runner the repository uses. If one is missing, the adapter exits with
  `mise is not on PATH` (or the runner's name), the job produces no records, and nothing is scored
  until the runner is installed: a missing runner never reads as a pass. `seikika doctor` runs
  the job's `check` (`list-tasks.py --check`), which names a missing runner or PyYAML before a
  report does.
- Workflow and agent-doc commands are read as text. A check run inside a script, or inside an
  action from another repository, is not seen; local composite actions are read.
- The public surface is the parameters above, the two scorecards and their rule names, the `Task`
  and `TaskRunner` fields, and the record shape. A renamed parameter keeps working, marked
  `deprecated:` with its replacement, until the next major version. It needs a Seikika that
  substitutes the package directory token in fragments
  ([packages.md](../../docs/design/packages.md) §3, D01M95S4SCV0HFGRSW0WHZT89F4).

## Test it

```sh
python3 packages/task-runner/tests/test_list_tasks.py
seikika test packages/task-runner/tests
```

`tests/fixtures/task-runner.ndjson` is the adapter's output for `tests/repository`, recorded with
mise 2026.11.14, just 1.59.0 and Task 3.55.0. After changing `tests/repository`, regenerate it with
`python3 packages/task-runner/list-tasks.py packages/task-runner/tests/repository --stage
maintainer:test --stage operator:validate --stage operator:monitor --stage operator:plan` and review
the diff. The Seikika-for-Seikika portal replays
the same records as `.seikika/fixtures/maintainer-task-runner.ndjson`; copy the file there too.
