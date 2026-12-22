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

## Trace checks before enrolling them

Start with a trusted copy of this package, Python 3.11 or later and PyYAML.
Run the reader against a checkout without running any of its tasks.

```sh
python3 -IB packages/task-runner/discover.py .
```

Read `routes` for each caller, its location, task chain, source files and
terminal check. The summary intersects named terminal tasks reached from GitHub
Actions and agent instructions. A direct call bypasses a named task. A missing
name is broken. Cycles and unsupported commands can return unknown. Look at
unknowns even when another path reaches the tool.

This reader follows root package scripts and simple mise runs and dependencies.
It reads workflow run steps and inline commands in root agent guides. A mention
can be an example. Conditions, shell state, delegated workflows, nested projects
and generated commands require review. A shared name proves neither equal
arguments nor execution. The reader cannot establish that CI protects a branch.
Use `--checks FILE` to supply a different [command vocabulary](checks.json).
A new practice can use command prefixes and excluded arguments without a CLI change.

When the route stops at a wrapper, inspect the exact invocation and source.
Prefer exposing the check as a named task that both callers use. If that is
impractical, ask a reviewer to cite the wrapper line and explain the arguments
and conditions. Leave uncertain cases unknown. For an unconditional call in
`custom.js`, pass a reviewed JSON array with `--bindings FILE`. Replace the
digest with the output of `sha256sum custom.js`.

```json
[{"source":"custom.js","argv":["node","custom.js"],"invokes":["tsc","--noEmit"],"sha256":"REPLACE_WITH_DIGEST"}]
```

The invocation must match exactly. The reader marks the route reviewed and
rejects a changed wrapper. The digest covers only that file. Review imported
code and environmental assumptions separately. Keep annotations under review
alongside the consumer. See the [paired experiment](../../experiments/task-inference/RESULTS.md).

## Ratchet adoption in a trusted checkout

The optional [fragment](adoption.yaml) adds three scorecards. The default
package stays unchanged. Copy the [example portal](../../.seikika/adoption/seikika.yaml)
and adapt its runner jobs, project, ESLint flat config and explicit file list.
The consumer owns enrollment and its baseline. These jobs run project code.
Use a trusted checkout with installed dependencies, a built CLI and runner,
and a populated Cargo cache with Clippy installed.

- Maintainers share a named check across CI and instructions to avoid drift.
  Inspect the route evidence and remove duplicate direct commands.
- For each enrolled script, ESLint must select the file and enable a rule.
  Then improve compiler membership and diagnostics before converting the file.
  The adapter reads one TypeScript project and respects per-file checking directives.
  It rejects project references. Review renames as enrollment changes.
- Each root workspace package should have a clean all-targets Clippy run.
  The adapter uses locked offline dependencies and requires completed artifacts.
  Review warning codes per package. This tracks clean packages under the current
  lint settings. It does not count repeated warnings or enforce every feature set.

In this repository run the following commands. Review the report before updating
the baseline and inspect the resulting diff. Retain existing subjects unless the
owner has reviewed a removal. To add coverage, enroll another source in the portal
and the corresponding native tasks.

```sh
mise run test:task-runner
mise run check:adoption
target/debug/seikika report .seikika/adoption --baseline .seikika/adoption/results.json --update
```
