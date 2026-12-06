---
title: Task runner standards
description: Catalog the tasks in mise, just, Task or package.json scripts, score them against each runner's docs, and check that CI and every SDLC stage call a task.
sidebar:
  label: Overview
  order: 1
---

The `task-runner` package reads the tasks a repository declares through each
runner's own listing and scores them. Use it when contributors, agents and CI
should run the same named commands, and you want to see where they still don't.

It supports two uses:

- **Keep tasks easy to find and run.** Each task gets a score for its
  description, portability to Windows, body length, name and use of
  deprecated or unstable runner features.
- **Make the task file the one front door.** Each runner configuration gets a
  score for validation, a pinned runner version, CI steps that call tasks
  instead of repeating commands, agent docs that name real tasks, and one task
  for each SDLC stage you list.

The package is in the Seikika source tree and has no release yet. Pin a source
revision that contains `packages/task-runner`.

## What it reads

| Runner | Listing it runs | File it also reads |
| --- | --- | --- |
| [mise](https://mise.jdx.dev/tasks/) 2026.11.14 or later | `mise tasks ls --json --hidden`, `mise tasks validate --json` | `mise.toml` (`run_windows`, `confirm`) |
| [just](https://just.systems/man/en/) | `just --dump --dump-format json` | `justfile` (`[windows]` recipes) |
| [Task](https://taskfile.dev/) | `task --list-all --json` | `Taskfile.yml` (command bodies) |
| npm, pnpm, Yarn or Bun | none | `package.json` `scripts` |

The first runner found in that order is the primary one. The package also reads
pull request workflows in `.github/workflows` and local composite actions in
`.github/actions`, plus `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` and
`.github/copilot-instructions.md`.

## Configure the package

You need Python 3 with PyYAML, Git, and each runner your repository uses on
`PATH`. Seikika runs the package's adapter from the package itself, so you
don't copy any file. List each stage that must have a task under `stages`.
Replace `<revision>` with the commit you pin.

```yaml
include:
  - package: github:seikika/seikika/packages/task-runner@<revision>
    with:
      stages: [maintainer:test, operator:validate]
```

Tag the task for each stage with `seikika:<layer>:<stage>`. For example, in
`mise.toml`:

```toml
[tasks."seikika:validate"]
description = "Validate the portal's manifest, schemas and CEL"
run = "seikika validate .seikika"
tags = ["seikika:operator:validate"]
```

To see what the package reads, run its adapter alone from your checkout root.
Set `SEIKIKA` to a clone of the Seikika source at the revision you pin. It
prints one NDJSON record per task and one per runner configuration:

```sh
python3 "$SEIKIKA/packages/task-runner/list-tasks.py" . --stage operator:validate
```

Then run `seikika report .seikika --all` and look for the **One front door for
tasks** and **Tasks anyone can find and run** scorecards. If the adapter exits
with `mise is not on PATH` or a similar message, install that runner. The
listing needs the runner because only the runner resolves includes, file tasks
and templates. [Pin and install a package](/packages/#pin-and-install)

## Read the results

| Level | Runner configuration | Each task |
| --- | --- | --- |
| Bronze | Validates, pins the runner version, uses no deprecated setting | Described, uses no deprecated feature |
| Silver | Scripts have tasks, CI calls tasks, docs name real tasks, formatted, no unstable setting | One command or a Windows variant, at most three commands, named like `check:docs`, stable features, stage tag matches its `seikika` command |
| Gold | A task for each listed stage, `mise.lock` committed, runner caches ignored | Arguments declared, generator inputs declared, destructive tasks confirm |

`ci-calls-tasks` is a measure: its evidence lists each check command a workflow
runs without a task, so the ratchet lets you move them one step at a time.
Setup commands such as `pnpm install` and `cargo build` don't count.

The Seikika repository runs this package on itself. Its mise configuration is
at bronze: CI still runs many check commands inline, and the repository has no
`mise.lock` yet.
[Package source and standard](https://github.com/seikika/seikika/tree/main/packages/task-runner)
