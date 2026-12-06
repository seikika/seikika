# Task Runner Standards: Cataloguing Tasks and Calling Seikika From Them

*Status: designed, 2026-12-06 (D01M94XJB5Q7H95Y1S8HVWW5G2P); nothing here is built. About the box
([seikika-and-tools.md](./seikika-and-tools.md)): carrying task runners as tools, reading what
they declare, and reporting it. It serves the package author SDLC (the `task-runner` package),
the operator SDLC (a portal repository's stage tasks) and the maintainer SDLC (this repository's
own tasks). The choice of runner is in [task-runners.md](./task-runners.md).*

---

## 1. Conclusion

**Seikika reads each runner's own task listing, scores the tasks against what that runner's docs
recommend, and names one task per SDLC stage for calling the Seikika CLI.**

| Part | What it is | Box or tool |
|---|---|---|
| **Catalog** (§2–3) | A `task-runner` package. Its adapter turns `mise tasks ls --json`, `just --dump --dump-format json`, `task --list-all --json` and `package.json` scripts into one NDJSON record per task, through the existing `ndjson` slot | Box: the runners are the tools, and the adapter only reshapes their output |
| **Scorecards** (§4) | `task-runner` for each repository's runner setup, `task-runner-tasks` for each task. Each rule cites the runner doc it comes from, or says it is Seikika's own choice | Box: rules over the records |
| **Stage tasks** (§5) | A naming and calling convention: `seikika:<stage>` tasks, each one `seikika` command. `seikika tasks config --for mise\|just\|task` prints them, and a rule checks they match the portal's stage records | Box: Seikika prints the runner's input and never runs the runner |

## 2. What is catalogued

| Kind | One per | Id |
|---|---|---|
| `TaskRunner` | Runner config at the checkout root, or in a `config_roots` / `mod` / `includes` child it resolves: `mise.toml`, `justfile`, `Taskfile.yml`, `package.json` | `task-runner:<runner>:<path>` |
| `Task` | Task the runner lists, hidden and internal tasks included | `task:<runner>:<name>` |

**Why an adapter and not new code in a connector.** No existing tool lints these configurations
across runners. Two runners can check their own: `mise tasks validate` checks references, and
`just --fmt --check` checks formatting. The facts all come from the runners' own listings, so the
adapter only reshapes them. It reads a config file directly in two places, because the listing
leaves something out:

| Gap in the runner's own output | Adapter reads | Upstream fix to ask for |
|---|---|---|
| mise's JSON has no `run_windows` or `confirm` | Those two keys from the TOML that `config_sources` names | Add both to `tasks ls --json` |
| Task's listing has names, descriptions and locations, but no `cmds`, `deps`, `sources` or `platforms` | The task's entry in the file at `location.taskfile` | A `--dump`-style JSON, like just's |
| just's dump is resolved for the host OS: `[windows]` recipes are dropped on Linux | The `[windows]`/`[unix]` attributes, from a second dump with `--set os`, or the justfile | A dump of every platform's recipes |

The adapter runs alone (`python3 packages/task-runner/list-tasks.py .` prints the records), and
every record carries `command`: the runner's own listing command that reproduces it.

## 3. The record shape

One shape for every runner, so a rule written once applies to all four (B6 in
seikika-and-tools.md). `raw` keeps the runner's own object for runner-specific rules.

| Field | mise (`tasks ls --json` + TOML) | just (`--dump-format json`) | Task (`--list-all --json` + Taskfile) | `package.json` |
|---|---|---|---|---|
| `name`, `nameParts` | `name`, split on `:` | `namepath`, split on `::` | `name`, split on `:` | key, split on `:` |
| `description` | `description` | `doc` | `desc` | — (`null`) |
| `hidden` | `hide` | `private` | `internal` | — |
| `depends` | `depends`, `depends_post`, `wait_for` | `dependencies[].recipe` | `deps`, `task:` calls | `pnpm`/`npm run` calls in the body |
| `commands` | `run[]` | `body` lines | `cmds` | the script string |
| `sources`, `outputs` | `sources`, `outputs` | `[cache]` inputs and outputs | `sources`, `generates` | — |
| `args` | names in `usage` | `parameters[].name` | `requires.vars` | — |
| `rawArgs` | `$1`/`$@` in `run` with no `usage` | `set positional-arguments` | `.CLI_ARGS` with no `requires` | always |
| `confirm` | `confirm` (TOML) | `[confirm]` attribute | `prompt` | — |
| `windows` | `variant` with `run_windows`; `portable` with no shell syntax; `needs-sh` for a shebang file task with no `.ps1` pair | `variant` with a `[windows]` recipe or shell; `needs-sh` otherwise | `portable` (built-in shell), or `skipped` when `platforms` excludes Windows | `portable` with no shell syntax, else `needs-sh` |
| `shellSyntax` | The constructs found in `commands`: pipe, `&&`/`\|\|`, redirection, `$(…)`, inline `VAR=` | same | same | same |
| `programs` | First word of each command | same | same | same |
| `tags`, `stages` | `tags`; `stages` from `seikika:<layer>:<stage>` tags | `[group]`; `[metadata("seikika:<layer>:<stage>")]` | none; `stages` from the name | none; from the name |
| `deprecated` | `output = "quiet"`, Tera `arg()`/`option()`/`flag()`, `experimental_monorepo_root` | `windows-shell`, `windows-powershell` | — | — |
| `unstable` | Features that need `experimental = true` (`cache`, `secrets`, `daemons`) | `set unstable` features (`[cache]`, `lists`, user functions) | `TASK_X_*` experiments | — |
| `seikika`, `stageMismatch` | The subcommand of the first command that runs `seikika` (`""` if none); whether that subcommand serves none of the task's `stages` (§5.4) | same | same | same |

A `TaskRunner` record adds the facts about the setup rather than one task:

| Field | From |
|---|---|
| `runner`, `path`, `tasks`, `undescribed` | The listing |
| `primary` | The first runner found, in the order mise, just, Task, `package.json` |
| `minVersion` | mise `min_version`; just `set minimum-version`; Task `version:`; `packageManager` |
| `ciPinned` | Every `jdx/mise-action`, `extractions/setup-just` or `go-task/setup-task` step in the workflows sets a version input |
| `validateErrors` | `mise tasks validate --json` issues of severity error; just's dump exit code and `warnings`; Task's exit code 100–111 |
| `formatted` | `just --fmt --check` for each justfile, modules included (it checks only the root file unless named); `null` for the others, which have no formatter |
| `locked` | `mise.lock` is tracked (mise only) |
| `unignoredCaches` | Which of `.task/`, `.justcache/` and `Taskfile.override.yml` the runner uses and Git does not ignore |
| `inlineCiChecks` | Check commands that a workflow run on `pull_request`, or a local composite action, runs without the runner: a test, lint or check tool, a script under `scripts/`, or `seikika` itself. Setup and install commands (`pnpm install`, `cargo build`, `scripts/ci-tools.sh`) don't count |
| `danglingTaskRefs` | Task names called from CI or agent instruction files (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.github/copilot-instructions.md`) that the runner doesn't list |
| `deprecated`, `unstable` | Runner-level settings: just's `windows-shell`, `set unstable`; mise `experimental = true` |
| `hasFormatter` | Whether the runner has a formatter (just only) |
| `shorthandCalls` | `mise <task>` written where `mise run <task>` is meant |
| `undelegated` | Tasks in a second runner that the primary runner doesn't call, and that don't call the primary runner |
| `stagesWithoutTask` | §5.4 |

## 4. The scorecards

Each rule says where it comes from. A rule marked *Seikika* is this design's choice, made because
agents find and run checks through the listing; it is not in the runner's docs.

### 4.1 `task-runner-tasks` (kind `Task`)

| Level | Rule | Check | From |
|---|---|---|---|
| bronze | `described` | `entity.runner == 'npm' \|\| entity.description != ''` | Task `agents.md` ("Give tasks a `desc:`"); just doc comments feed `--list`; mise shows one in every example. *Seikika* for mise, whose docs don't require it |
| bronze | `no-deprecated` | `size(entity.deprecated) == 0` | mise deprecations with removal dates; just README (`windows-shell` replaced by `[windows] set shell`) |
| silver | `portable` | `entity.windows in ['portable', 'variant', 'skipped']` | Task `agents.md` ("A task is only cross-platform if its commands are"); mise `file-tasks.md#windows`; just README, Windows Shell |
| silver | `short-body` | `size(entity.commands) <= 3` | Task style guide rule 9; mise `toml-tasks.md` ("Move longer scripts to file tasks"). The number is a choice (thresholds.md) |
| silver | `named-in-groups` | `entity.nameParts.all(p, p.matches('^[a-z0-9]+(-[a-z0-9]+)*$'))` | Task style guide rules 7–8; mise `running-tasks.md` |
| silver | `stable-features` | `size(entity.unstable) == 0` | Task experiments page ("do not use these features in a production environment"); just `set unstable`; mise experimental flags |
| silver | `stage-command` | `!entity.stageMismatch` | §5.2 S2: a task tagged for a stage runs the Seikika command that serves it |
| gold | `args-declared` | `!entity.rawArgs` | mise `task-arguments.md` ("instead of reading `$1`"); Task `agents.md` (`requires:`) |
| gold | `inputs-declared` | `entity.runner == 'just' \|\| !(entity.nameParts[0] in ['gen', 'generate']) \|\| size(entity.sources) > 0` | mise `caching.md`; Task `guide/up-to-date.md`. just is exempt while `[cache]` is unstable. `build` tasks are exempt: compilers such as cargo and Astro track their own inputs, and declaring them twice only goes stale |
| gold | `destructive-confirmed` | `!(entity.nameParts[0] in ['deploy', 'publish', 'release', 'clean']) \|\| entity.confirm` | mise `task-configuration.md` (`confirm` "for tasks that are destructive or slow"); just `[confirm]` |

### 4.2 `task-runner` (kind `TaskRunner`)

| Level | Rule | Check | From |
|---|---|---|---|
| bronze | `config-valid` | `entity.validateErrors == 0` | mise `cli/tasks/validate.md` ("so you can run it in CI") |
| bronze | `runner-pinned` | `entity.minVersion != '' && entity.ciPinned` | mise `continuous-integration.md`; Task `taskfile-versions.md`; just README, Requiring a Minimum Just Version |
| bronze | `no-deprecated-settings` | `size(entity.deprecated) == 0` | just README (`windows-shell` replaced by `[windows] set shell`) |
| silver | `one-entry-point` | `size(entity.undelegated) == 0` | *Seikika* (D01M94XJB5Q7H95Y1S8HVWW5G2P §2): a second runner is fine when the two call each other |
| silver | `ci-calls-tasks` | `size(entity.inlineCiChecks) == 0`, measured as the count so the ratchet allows paying it down | *Seikika*: one name for each check, in CI and locally |
| silver | `docs-name-tasks` | `size(entity.danglingTaskRefs) == 0 && size(entity.shorthandCalls) == 0` | mise `running-tasks.md` (write `mise run`); *Seikika* for dangling names |
| silver | `formatted` | `entity.formatted != false` | just README, Formatting and dumping justfiles |
| silver | `stable-settings` | `size(entity.unstable) == 0` | as `stable-features`, for settings that apply to every task |
| gold | `stage-tasks` | `size(entity.stagesWithoutTask) == 0` | §5.4 |
| gold | `locked` | `entity.runner != 'mise' \|\| entity.locked` | mise `continuous-integration.md` (commit `mise.lock`, `install --locked`) |
| gold | `caches-ignored` | `size(entity.unignoredCaches) == 0` | Task `guide/up-to-date.md` and `running-tasks.md`; just README, Cached Recipes |

**How it joins the existing standards.** `maintainer-agent-doc`'s `checks-run-in-ci` (D83) matches
a command's tool and subcommand. For `mise run <task>` it matches the whole task name, so
`mise run check` doesn't pass because CI runs `mise run check:ui`. A workflow that runs
`mise run <task>` also counts as running the task's commands and those of its dependencies, read
statically from `mise.toml` (`crates/seikika-maintainer-facts/src/mise.rs`), and a task whose
dependencies CI all runs counts as run. `just` and `task` calls are not matched yet.

## 5. Calling the Seikika CLI from a task

### 5.1 The names

Each SDLC stage that has a Seikika command gets one task, named `seikika:<stage>`. The stages are
those in `.seikika/sdlc/stages/`. `{portal}` defaults to `.seikika`.

| Layer | Stage | Task | Command | Status of the command |
|---|---|---|---|---|
| operator | author, validate | `seikika:validate` | `seikika validate {portal}` | built |
| operator | test | `seikika:test` | `seikika test {portal}` | built |
| operator | build-connector | `seikika:doctor` | `seikika doctor {portal}` | built |
| operator | build-connector | `seikika:tools` | `seikika tools install {portal}` | built |
| operator | plan | `seikika:plan` | `seikika plan {portal} --local --base {base}` | partial: `--remote` is M6 |
| operator | preview, deploy, verify | `seikika:preview`, `seikika:deploy`, `seikika:verify` | Reserved | designed |
| operator | monitor | `seikika:report` | `seikika report {portal} --baseline {portal}/results.json --ci` | built |
| operator | monitor | `seikika:report:update` | `seikika report {portal} --baseline {portal}/results.json --update` | built |
| operator | monitor | `seikika:assess` | `seikika assess check {portal}` | built |
| package author | test | `seikika:package:test` | `seikika test packages/{name}/tests` | partial |
| package author | package, distribute | `seikika:package:package`, `seikika:package:distribute` | Reserved | missing |
| user | discover | `seikika:mcp` | `seikika mcp --url {url}` | built |
| — | — | `seikika:check` | `depends` on `seikika:validate` and `seikika:test` | — |

just recipe names can't contain `:`, so a justfile uses `seikika-<stage>` and carries the stage in `[metadata]` (S6). Reserved names are not defined until their command exists. A repository adds a portal suffix
when it has more than one portal (`seikika:test:billing`).

### 5.2 The rules for each stage task

| # | Rule | Why |
|---|---|---|
| S1 | The body is one `seikika` command: no shell syntax, no second command | It runs under `cmd`, PowerShell and `sh`, and under any of the three runners |
| S2 | The portal path is written in the command, never taken from the working directory | The same task gives the same answer from any directory the runner starts in |
| S3 | Extra arguments are forwarded. mise appends them to a task with no `usage` (`raw_args = true` when they look like mise's own flags); just takes `*args` and `{{args}}`; Task takes `{{.CLI_ARGS}}` | CI and agents add `--format json`, `--skip …` or `--fail-on-unknown` without a second task. A mise `usage` spec stops the appending, and reading `${usage_args}` is shell syntax (S1). just's `{{args}}` splits an argument that contains a space |
| S4 | The exit code is passed through | `seikika report` exits 1 on a regression, and CI reads that. mise and just pass it through (checked: 3 → 3). Task does only with `-x`, and otherwise exits 201, so CI calls `task -x` |
| S5 | `seikika` is pinned where the runner reads pins: `[tools]` for mise (the starter's `mise.example.toml`); for just and Task, the tool installer the repository uses, checked by `seikika:doctor` | The task runs the version the portal was written for |
| S6 | Tagged with the stage: mise `tags = ["seikika:<layer>:<stage>"]`; just `[metadata("seikika:<layer>:<stage>")]`; Task by its name alone | The stage is machine-readable even when a repository renames a task |
| S7 | CI calls the task, not the command: `mise run seikika:report -- --ci` | One name locally and in CI, and `ci-calls-tasks` passes |
| S8 | Nothing Seikika-specific in the task: no wrapper script and no environment that changes what `seikika` reports | Take-it-out: the command in the body is the command a person runs |

### 5.3 What Seikika prints

`seikika tasks config --for mise|just|task [portal]` prints the stage tasks for the stages
whose commands are built, in the runner's own syntax, as `seikika tools config --for mise` prints
pins (tool-installation.md). `seikika init` offers to append them. For mise:

```toml
[tasks."seikika:validate"]
description = "Validate the portal's manifest, schemas and CEL"
run = "seikika validate .seikika"
tags = ["seikika:operator:validate"]

[tasks."seikika:report"]
description = "Score the repository and ratchet against the committed baseline"
run = "seikika report .seikika --baseline .seikika/results.json"
tags = ["seikika:operator:monitor"]
```

The same task for just and Task:

```just
# Validate the portal's manifest, schemas and CEL
[metadata("seikika:operator:validate")]
seikika-validate *args:
    seikika validate .seikika {{args}}
```

```yaml
version: '3'
tasks:
  seikika:validate:
    desc: Validate the portal's manifest, schemas and CEL
    cmds:
      - seikika validate .seikika {{.CLI_ARGS}}
```

All three were run with a stand-in `seikika` that prints its arguments:
`mise run seikika:report -- --ci` ran `seikika report .seikika --baseline .seikika/results.json
--ci`, and the tags and `metadata` appeared in the runners' JSON listings. S7 adds `--ci` in CI,
so the local task stays usable for a person reading the report. just recipe names can't contain
`:`, so the just form is `seikika-validate` and its stage comes from `metadata`.

### 5.4 How it is scored

The stages that must have a task are a package parameter: the adapter takes one
`--stage <layer>:<stage>` for each, and the `TaskRunner` record's `stagesWithoutTask` lists those
no task is tagged with. The stage records in `.seikika/sdlc/stages/` are unchanged. Adding a
`task:` field to them would have changed their schema and staled every stage assessment, and a
repository adopting the package may have no stage records at all.

A task tagged for a stage fails `stage-command` when it runs `seikika` with a subcommand that
serves none of its stages, for example a task tagged `operator:monitor` that runs `seikika test`.
`list-tasks.py`'s `STAGE_COMMANDS` holds that map, from the stage records' `commands`. A task that
doesn't run `seikika` passes, so `pnpm verify:package` can serve `package-author:test`.

## 6. This repository

The predictions, made before the package was built: `task-runner` would pass bronze, fail silver
`ci-calls-tasks` and `one-entry-point`, and fail gold `stage-tasks` and `locked`.

The result, with the package included in S4S as `maintainer-task-runner` and 45 tasks in
`mise.toml` (R1, R4):

| Prediction | Result |
|---|---|
| bronze | Bronze, as predicted |
| `ci-calls-tasks` fails | Fails: 129 check commands in pull request workflows still run inline, down from 150 before CI's single-command checks moved to `mise run` (R2). It is a measure, so the ratchet allows the rest to move one at a time |
| `one-entry-point` fails | Passes: each root `package.json` script is called from a mise task, so `undelegated` is empty |
| `stage-tasks` fails | Passes: each of the nine stages S4S lists has a tagged task |
| `locked` fails | Fails: no `mise.lock` (R5) |

Each of the 45 tasks reaches gold on `maintainer-task-runner-tasks` except five at bronze, which
fail `portable`: `acceptance:m2`–`m5` and `check:generated` run shell scripts. The `package.json`
scripts are a second runner record at gold.

## 7. Next

| # | Item | Status |
|---|---|---|
| T1 | Build `packages/task-runner`: the adapter, fixtures for each runner from the configs checked in the [research log](../research-log/2026-12-06-task-runners-mise-just-task-and-the-field.md), the two scorecards, and `seikika test` cases for each rule. Include it in S4S | Done |
| T2 | `seikika tasks config --for mise\|just\|task`, with a skill under `plugins/seikika-operator/skills/` | Open |
| T3 | Run the printed tasks on Windows under each runner (checked on Linux only) | Open |
| T4 | The `stage-tasks` and `stage-command` checks (§5.4) | Done, through a package parameter instead of stage records |
| T5 | Teach `checks-run-in-ci` to match task names (§4.2) | Done for mise; `just` and `task` open |
| T6 | Ask upstream for the three listing gaps in §2 | Open |

## Sources

- [task-runners.md](./task-runners.md) and its sources: mise 2026.12.3, Task 3.55.0 and just
  1.59.0, read from their repositories and run here
- [seikika-and-tools.md](./seikika-and-tools.md): slots, fittings, take-it-out (B1, B6)
- [runner-connector.md](../reference/runner-connector.md): the `ndjson` slot
- [finding-tools.md](./finding-tools.md): the command inventory behind `inlineCiChecks`
- [agents-md-standards.md](./agents-md-standards.md): `checks-run-in-ci` (D83)
- [tool-installation.md](./tool-installation.md): `seikika tools config`, the model for `seikika tasks config`
- `.seikika/sdlc/stages/*.yaml` and `plugins/seikika-operator/skills/{validate,test,plan,report,doctor,mcp}/SKILL.md`: each stage's command
