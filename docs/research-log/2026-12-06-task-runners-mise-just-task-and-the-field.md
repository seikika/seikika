---
date: 2026-12-06
---

# Task runners: mise, just, Task and the field

mise 2026.12.3, just 1.59.0 and Task 3.55.0 were installed in scratch directories and run on
Linux. Their docs were read from shallow clones of their repositories. The rest of the field was
read from clones only. The results back
[task-runners.md](../design/task-runners.md) and
[task-runner-standards.md](../design/task-runner-standards.md) (D01M94XJB5Q7H95Y1S8HVWW5G2P).
Nothing was run on Windows or macOS.

## Installs

| Runner | How | Version |
|---|---|---|
| mise | Release tarballs from GitHub: `mise-v2026.11.14-linux-x64.tar.gz` (this repository's `min_version`) and `v2026.12.3` | 2026.11.14, 2026.12.3 |
| just | `uv tool install rust-just` | 1.59.0 |
| Task | `uv tool install go-task-bin` | 3.55.0+pypi |

## Overhead on this repository

A scratch worktree of this repository ran the same two checks (`decision-id.py --self-test` and
`research-log.py check`) through each runner. Each runner ran them in parallel. mise used the
worktree's `mise.toml` plus prototype tasks, with `MISE_OFFLINE=1`.

| Runner | Runs 1–3 |
|---|---|
| mise | 6.7 s (failed: auto-install of the missing pins, offline), 162 ms, 159 ms |
| just | 62 ms, 66 ms, 61 ms |
| Task | 109 ms, 131 ms, 112 ms |
| Both commands bare, in sequence | 91 ms |

`mise run` resolves every `[tools]` pin before it runs a task, and installs the missing ones
unless `MISE_TASK_RUN_AUTO_INSTALL=false`. With the pins uninstalled and `mise-versions.jdx.dev`
unreachable from this session, one run spent 68 s retrying before it ran the task. With
`MISE_OFFLINE=1` it took 95 ms. `mise tasks validate --json` reported 0 errors for the prototype
tasks. `mise tasks ls --json` listed their `tags`.

## The stage-task convention

A stand-in `seikika` that prints its argv was put on `PATH`.

| Check | Result |
|---|---|
| mise task with no `usage`: `mise run seikika:validate -- --format json --skip a,b` | Appended: `validate .seikika --format json --skip a,b`. Also without `--` |
| mise task with `usage = 'arg "[args]..." var=#true'` | **Not forwarded**: `validate .seikika`. The design dropped this form |
| mise task with `raw_args = true`: `mise run seikika:report --ci` | Appended |
| mise exit code (`exit 3`) | 3 |
| just `*args` / `{{args}}` | Appended; exit 3 → 3 |
| just `[metadata("seikika:operator:validate")]` | In the dump: `attributes: [{"metadata": ["seikika:operator:validate"]}]` |
| Task `{{.CLI_ARGS}}` | Appended. A first try with `cmds: [seikika validate .seikika {{.CLI_ARGS}}]` failed with exit 109: in a YAML flow sequence, `{{` starts a mapping, so the command must be a block item or quoted |
| Task exit code | 201 without `-x`; 3 with `-x` |

## Features checked by running them

- **mise:** `depends` runs in parallel; a cross-project `depends` in monorepo mode runs in that
  project's directory; root tasks are renamed `//:name` in monorepo mode, the JSON `name`
  included; `run_windows` and `confirm` are absent from `tasks ls --json` and `tasks info --json`;
  an unknown task key is a TOML parse error.
- **just:** `[parallel]` interleaved output; the unstable `[cache]` skipped an unchanged rerun and
  reran after an input changed; `just --fmt --check` ignored a misformatted `mod` file; the dump
  drops `[windows]` recipes on Linux; the deprecated `set windows-shell` printed no warning;
  `--fmt-files` is not in 1.59.0.
- **Task:** two 1-second `deps` took 1.05 s; checksum skipping ignored `touch` and reran after a
  content change; `--list-all --json` reported `up_to_date: false` for an up-to-date task whose
  `generates` was templated, and for a `status:` task; with `PATH` emptied, `mkdir`, `ls` and
  `rm` still ran under `coreutils: auto` on Linux, which the docs describe only for Windows.

## The rest of the field

Read from shallow clones; release dates are the commit dates of the release tags. The GitHub API
was refused for these repositories, so stars and the archive flag were not read.

| Tool | Latest release read | Note |
|---|---|---|
| moon | v2.6.8, 2026-11-30 | `moon query tasks` prints JSON; brings proto |
| Nx | 24.1.1, 2026-12-03 | Needs Node, even through the `nxw` wrapper |
| Turborepo | v2.11.13, 2026-11-18 | `turbo ls --output=json` is experimental |
| pnpm | v12.27.0, 2026-12-04 | `tasks.dependsOn`, `pnpm -r run --dry-run --json`; not checked in the pinned 11.25.0 |
| Earthly | v0.8.16, 2025-07-16 | README: no longer actively maintained |
| cargo-make | 0.37.24, 2025-01-18 | Later commits are dependency updates |
| Pants | 2.33.2, 2026-11-01 | Windows through WSL2 only |
| devbox | 0.23.0, 2026-11-23 | `install.sh` accepts Linux and macOS only |
| pixi, Dagger, Mage, doit, invoke, nox, Bazel, Buck2, GNU Make | — | See task-runners.md §3 |
