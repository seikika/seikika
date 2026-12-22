---
title: Worked example — Find the task an agent can't use
description: "A maintainer finds why a task fails the task-runner scorecard and which fix moves it up."
sidebar:
  label: Worked example
  order: 3
---

An agent lists a repository's tasks to find its lint command, and `lint` has no
description. The maintainer wants to know what else stops that task from being
one an agent or a Windows contributor can run.

## Replay the fixture

The fixture is the output of `list-tasks.py` for a small repository that uses
mise, just, Task and npm scripts, recorded with mise 2026.11.14, just 1.59.0 and
Task 3.55.0. [Install Seikika 0.16.0](/start/versions/#build-a-tagged-example) and run these commands from
the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0).
The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/task-runner/tests
seikika report packages/task-runner/tests --fixtures -o html --out report.html
```

The first command ends with `19 passed, 0 failed`.

## Inspect the result

Open the report in a browser and find `task:mise:lint` in the catalog. It is at
none on **Tasks anyone can find and run**: `described` fails with
`mise.toml: lint has no description`. Open **Portable** to see the second
failure: its body reads a shell variable, so it needs `sh`.

![The described rule fails for the lint task, with the fix and the evidence line naming mise.toml.](/packages/screens/task-runner.png)

Add a `description` to the task and move the variable into a script the task
calls, or add a `run_windows` variant. Then find `task-runner:mise:mise.toml`,
whose `docs-name-tasks` evidence lists `publish-docs`, a task the fixture's
agent instructions call that doesn't exist, and `check:docs`, which they call
with the `mise check:docs` shorthand instead of `mise run check:docs`.

[Package overview](/packages/task-runner/) · [Parameter reference](/packages/task-runner/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.16.0/packages/task-runner/tests)
