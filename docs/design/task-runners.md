# Task Runners: One Name for Every Script

*Status: researched, 2026-12-06 (D01M94XJB5Q7H95Y1S8HVWW5G2P). About a tool the box carries
([seikika-and-tools.md](./seikika-and-tools.md)): the task runner that names this repository's
scripts and checks. It serves the maintainer SDLC (this repository's own loop), and the choice is
reused by the package author and operator SDLCs in [task-runner-standards.md](./task-runner-standards.md).*

---

## 1. Conclusion

**Use mise tasks.** The runner-up is Task (go-task), and npm/pnpm scripts stay as the npm
workspace's own interface.

| Need | mise tasks | Task | just | Root `package.json` today |
|---|---|---|---|---|
| Already installed by every contributor and CI job here | **Yes** (it pins every tool, D90) | No | No | Yes (pnpm) |
| Runs with the pinned tool versions | **Yes**, `[tools]` and `[env]` are applied to each task | No | No | Node only |
| Reaches Rust, Python and shell as well as npm | Yes | Yes | Yes | No |
| Windows without `sh` | `cmd` or `pwsh` by default; `run_windows`; paired `.sh` and `.ps1` file tasks | **Best**: a built-in POSIX shell (mvdan/sh) and built-in core utilities | Needs `sh` by default; `[windows] set shell` | `shellEmulator` |
| Machine-readable listing for Seikika and agents | `mise tasks ls --json`, `tasks info --json`, `tasks validate --json` | `task --list-all --json` | `just --dump --dump-format json` | `package.json` itself |
| Validates its own config | **`mise tasks validate`** (exits 1 on errors) | Parse errors only (exit 100–111) | Parse errors; `--fmt --check` for the root file | No |
| Skips unchanged work | `sources`/`outputs` (mtime or hash), `--affected` | `sources`/`generates` (checksum by default) | Unstable `[cache]` only | No |
| Pins itself | `min_version`; `jdx/mise-action` version; `mise.lock` for tools | `version:` is a minimum only | `set minimum-version` (a minimum only) | `packageManager` |
| Maintenance | MIT; 12–29 releases a month; CalVer, 12-month deprecations | MIT; a minor release every 1–2 months | CC0; one maintainer, "not currently accepting pull requests" | — |

**Why mise wins here** is one reason the others can't match: it already holds the pins. A mise
task runs `cargo`, `pnpm`, `python3`, `yamark`, `zizmor` and `seikika` at the versions this
repository declares, and adopting it adds no program, no config format and no install step. Task
would be the pick for a repository that has no tool installer, or whose contributors mostly use
Windows without Git Bash.

**What mise costs**, and how this design pays for it:
- **Fast release cadence.** Pin it: `min_version` in `mise.toml` (already 2026.11.14) and the
  `jdx/mise-action` version in CI. mise's own deprecations give 12 months' notice.
- **Inline `run` uses `cmd` on Windows.** Keep each task body to one command with no shell syntax
  (§4). Put logic in `scripts/`, in Python where it must be portable.
- **Tasks are coupled to the full tool set.** `mise run` resolves every pin before it runs a task,
  and auto-installs missing tools. In CI, where jobs install only the tools they need, set
  `MISE_TASK_RUN_AUTO_INSTALL=false` (§5).
- **`run_windows` is missing from the JSON listing.** Seikika's adapter reads it from the config
  file (task-runner-standards.md §3).

## 2. The problem in this repository

The same commands are written out in five places, which drift:
- [AGENTS.md](../../AGENTS.md)'s check list;
- [maintainer-sdlc.md](./maintainer-sdlc.md)'s check pyramid (about 20 commands);
- 120 `run:` steps in `.github/workflows/ci.yml`;
- the root `package.json` (12 scripts, npm workspace only);
- `commands:` in each record in `.seikika/sdlc/stages/`.

`maintainer-agent-doc`'s `checks-run-in-ci` rule (D83) already catches drift between AGENTS.md and
CI, but only by matching tool and subcommand. A task name makes the match exact: AGENTS.md says
`mise run check:decisions`, CI runs `mise run check:decisions`, and the stage record lists the
same task.

## 3. The field

Each runner was read from its own repository, and mise, just and Task were run here
([research log](../research-log/2026-12-06-task-runners-mise-just-task-and-the-field.md)).

| Runner | Version (date) | Why not chosen for this repository |
|---|---|---|
| **mise tasks** | 2026.12.3 (2026-12-04) | Chosen (§1) |
| **Task** | 3.55.0 (2026-12-01) | Runner-up: a second binary and pin beside mise. Its `up_to_date` field read `false` for tasks that were up to date when `generates` was templated |
| **just** | 1.59.0 (2026-10-14) | No tool pinning and no stable skip-if-unchanged. `sh` by default on Windows. `--fmt --check` skips `mod` files. One maintainer |
| pnpm scripts | 11.25.0 pinned here; 12.27.0 current | Reach only the npm workspace. pnpm 12 adds `tasks.dependsOn` and a JSON dry run; the pinned 11.x was not checked for them |
| GNU Make | 4.4.1 (2023-02-26) | No native Windows build; no listing |
| moon | 2.6.8 (2026-11-30) | The strongest polyglot option, but it brings proto, a second tool pinner, and a project model this repository doesn't need |
| Nx, Turborepo | 24.1.1; 2.11.13 | Nx needs Node and runs a daemon by default. Turborepo expects a `package.json` per project |
| Bazel, Buck2, Pants | 9.3.3; dated tags; 2.33.2 | Build systems: adopting one means rewriting the build. Pants has no native Windows |
| pixi, devbox | 0.86.0; 0.23.0 | Second environment managers (conda, Nix); devbox has no Windows |
| Dagger, Earthly | 0.21.12; 0.8.16 | Need a container engine. Earthly's README says it is no longer actively maintained |
| cargo-make, `xtask` | 0.37.24 (2025-01-18); a pattern | Rust-only. cargo-make has no JSON listing and its last release was in January 2025 |
| Mage, doit, invoke, nox | — | Need Go or Python as the entry point. nox could still run Python test sessions behind a task |

**Measured here** (Linux, the same two checks, three runs each): mise 160 ms, just 62 ms, Task
110 ms, the two commands run bare in sequence 91 ms. The runners ran the two checks in parallel. mise's
overhead is under a tenth of a second. One mise case is slow: with pins not installed and
its versions host unreachable, `mise run` spent 68 s retrying before it ran the task. With
`MISE_OFFLINE=1` or the tools installed, it did not.

## 4. How this repository writes tasks

| Convention | Source |
|---|---|
| Every task has a `description` | Seikika's own rule. Agents find tasks through `mise tasks ls`, and Task's agent guide asks for `desc:`. mise's docs show it in every example but don't require it |
| Names are kebab-case words in `:` groups: `check:decisions`, `test:rust`, `seikika:report` | mise `tasks/running-tasks.md`; Task style guide rules 7–8 |
| One command per task body: a tool, a script or another task. No pipes, `&&`, redirection or `$(…)` | Seikika's rule, so the body runs under `cmd`, PowerShell and `sh`. mise and Task both say to move long scripts to files |
| Logic lives in `scripts/` (Python when it must run on Windows) | mise `tasks/toml-tasks.md`; Task style guide rule 9 |
| Documentation and CI write `mise run <task>`, never the `mise <task>` shorthand | mise `tasks/running-tasks.md`: a future subcommand could take the name |
| Tasks with outputs declare `sources` and `outputs` | mise `tasks/caching.md` |
| Arguments use a `usage` spec, not `$1`, and each one is quoted: `{{usage.out \| quote}}` | mise `tasks/task-arguments.md`. mise substitutes the argument before the shell parses the line, so an unquoted path with a space splits and `$(…)` in it runs. `mise run check:tasks` checks it (`crates/seikika-maintainer-facts/examples/execution/task_runs.rs`) |
| A body that starts with a tracked script finds it executable (mode 100755 in git) or names its interpreter (`bash scripts/x.sh`) | Seikika's rule: a checkout's file mode can differ from git's, so the task passes locally and fails in CI with exit 126. `mise run check:tasks` checks it |
| Each task's `tags` name its SDLC stage, `seikika:<layer>:<stage>` (`seikika:maintainer:test`) | mise `tasks/task-configuration.md`: "so CI can find a project's checks without guessing from task names"; the stage form is [task-runner-standards.md](./task-runner-standards.md) §5 |
| A task that publishes, releases or deletes sets `confirm` | mise `tasks/task-configuration.md` |
| The underlying command still works alone: `pnpm check:coupling`, `cargo test`, `python3 scripts/…` | Take-it-out (D01M7ZRAJT47W11X5X3FEJ6QTX8) |

**The first tasks**, one for each row of the check pyramid and each `commands:` entry in the
maintainer stage records:

| Task | Runs | Stage |
|---|---|---|
| `setup` | `pnpm install --frozen-lockfile` | build |
| `build:ui`, `build:rust`, `build` | `pnpm build`; `cargo build`; both | build |
| `test:rust`, `lint:rust` | `cargo test`; `cargo clippy --all-targets -- -D warnings` | test |
| `check:coupling`, `check:decisions`, `check:research-log`, `check:parity`, `check:yaml` | the commands AGENTS.md names today | test |
| `check:ui`, `storybook:probe` | `pnpm check`; `pnpm storybook:probe` | design-review |
| `check:generated` | `scripts/check-generated.sh` (the pre-push check) | test |
| `acceptance:m2` … `acceptance:m5` | `scripts/m2…m5-acceptance.sh` | verify |
| `seikika:test`, `seikika:report`, `seikika:report:update` | the S4S commands, by the convention in [task-runner-standards.md](./task-runner-standards.md) §5 | test, monitor |
| `check` | `depends` on the fast checks: what to run before a push | test |

## 5. CI

- CI jobs keep installing only the tools they need (`scripts/ci-tools.sh`, the setup actions), and
  call `mise run <task>` with `MISE_TASK_RUN_AUTO_INSTALL=false`. `jdx/mise-action` installs mise
  at the pinned version with `install: false`, as `.github/workflows/mise.yml` already does.
- A job that needs a task's tools and has none installs them with `mise install <tool>`, not a
  second pin.
- Each CI step that runs a check is a task. Setup steps (checkout, caches, artifact upload) stay
  in the workflow.
- `mise tasks validate` runs in the fast job (`mise run check:tasks`).
- The composite action `.github/actions/mise-tasks` does this for every job that calls a task: mise
  2026.11.14 through `jdx/mise-action` with nothing installed, and `MISE_TASK_RUN_AUTO_INSTALL=false`,
  `MISE_OFFLINE=1` and the workspace trusted. `MISE_OFFLINE=1` keeps mise from fetching version
  lists for the `[tools]` a job did not install; without it a task waits on the network first.

## 6. Next

| # | Item | Status |
|---|---|---|
| R1 | Add the §4 tasks to `mise.toml`; point AGENTS.md and maintainer-sdlc.md at them | Done: 45 tasks |
| R2 | Move CI's check steps to `mise run` (§5). Check on GitHub's runners that `MISE_TASK_RUN_AUTO_INSTALL=false` avoids the resolution delay measured in §3 | Done: every check a pull request runs is a named task. Loops, redirects and `$RUNNER_TEMP` paths stay in the workflow around `mise run TASK ARGS`; tasks take arguments through `usage` and quote them (`{{usage.x \| quote}}`). The package leaves out post-merge, other-event, consumer-directory, second-checkout and quoted-argument commands |
| R3 | Check on Windows that the one-command bodies run under `cmd`, and whether mise's Python provides `python3` there | Open |
| R4 | Tag a task for each SDLC stage (task-runner-standards.md §5.4) | Done through tags and the package's `--stage` list; the stage records are unchanged |
| R5 | Commit `mise.lock` (`mise lock`), as mise's CI docs recommend | Open: the cloud sessions that built R1 and the pin check could not reach mise's version lists. Meanwhile `mise run check:pins` holds every other pin site to `mise.toml`'s `[tools]` |
| R6 | A DX Benchmark before claiming that this makes Seikika easier for agents: agents find and run a repository's checks with stage tasks, against the same fork with a README of commands | Open |

## Sources

- `jdx/mise` at `08d5d327` (2026-12-05), v2026.12.3: `docs/tasks/` (`index.md`, `toml-tasks.md`,
  `file-tasks.md`, `running-tasks.md`, `task-configuration.md`, `task-arguments.md`, `caching.md`,
  `monorepo.md`, `architecture.md`), `docs/cli/tasks/validate.md`, `docs/continuous-integration.md`,
  `docs/releases.md`, `schema/mise.json`
- `go-task/task` at `ca3c0cd` (2026-12-03), v3.55.0: `website/src/latest/docs/styleguide.md`,
  `agents.md`, `guide/up-to-date.md`, `guide/dependencies.md`, `guide/platforms.md`,
  `reference/cli.md`, `experiments/`, `public/schema.json`
- `casey/just` at `3af006f` (2026-12-06), 1.59.0: `README.md` (Prerequisites, Windows Shell,
  Cached Recipes, Modules, Formatting and dumping justfiles, Backwards Compatibility),
  `src/unstable_feature.rs`
- Shallow clones of pnpm, moon, Nx, Turborepo, Bazel, Pants, pixi, devbox, Dagger, Earthly,
  cargo-make, Mage, doit, invoke and nox; release dates from their tagged commits. Stars and the
  GitHub archive flag could not be read from this session
- [tool-installation.md](./tool-installation.md): why mise is already the installer
- [agents-md-standards.md](./agents-md-standards.md): `checks-run-in-ci` (D83)
