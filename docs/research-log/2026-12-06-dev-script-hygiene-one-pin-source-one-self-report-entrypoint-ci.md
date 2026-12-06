---
date: 2026-12-06
---

# Dev script hygiene: one pin source, one self-report entrypoint, CI through tasks


**Result:** every check a pull request runs now goes through a named mise task
(`maintainer-task-runner` `ci-calls-tasks` passes: 128 inline commands before, 0 after). Every
tool version pinned outside `mise.toml` is checked against its `[tools]` by `mise run check:pins`,
and CI, Pages, the Cloudflare preview and the local site preview set up the self-report through
one script, `scripts/self-report.sh` (`mise run report:self`). A local ratchet run reports no
regressions.

| Check | Result here |
|---|---|
| `python3 scripts/check-pins.py --seikika target/debug/seikika` | Pass. It found `pipx:coverage` 7.18.0 pinned by the portal but missing from `mise.toml`; added |
| `scripts/test_check_pins.py` (drift per site, unknown installer case, missing site, portal comparison with a stub binary) | 9 tests pass |
| `mise tasks validate` | 115 tasks valid |
| The new tasks, run one by one with `mise run` | Pass, except two needing what this clone lacked: `rehearse:pre-edit` needs full history (passed after `git fetch --unshallow`) and `check:language-coverage` needs a clean worktree (CI has one) |
| `scripts/self-report.sh --setup-only` with `GITHUB_PATH`/`GITHUB_ENV` set | Pass; writes the venv, tools and binary directories and the OSV cache variable. bats was copied in by hand: codeload.github.com answers 403 to this session |
| The full self-report in ratchet mode (`--ci`) | No regressions; the baseline is out of date only because scores improved |
| actionlint 1.7.12 and zizmor 1.32.0 on the edited workflows and action | No findings |
| `packages/task-runner/tests/test_list_tasks.py` | 24 tests pass |

Two findings changed the design:

1. The first ratchet run regressed `maintainer-connector` (`exercised-in-ci`),
   `maintainer-observability` (`otlp-export-tested`) and two `operator-cli` `exercised` rules.
   Each detector read workflow text only, so moving `seikika connector test`, the OTel score
   script and `seikika skills check` into tasks hid them. The maintainer and workspace connectors
   now expand `mise run TASK` into the task's `run` body (`seikika_connect::facts::tasks`), and
   the workspace connector's file captures include `mise.toml`.
2. mise interpolates `{{usage.x}}` into the shell unquoted: `mise run b -- '$(git rev-parse HEAD)'`
   ran the command substitution. Every usage argument is now written `{{usage.x | quote}}`, which
   mise 2026.11.14 quotes for `sh`. The task-runner adapter split that filter's `|` as a pipe and
   reported a program named `quote}}`; `segments()` now leaves templates whole.

The task-runner package's `ci-calls-tasks` now leaves out commands no pull request runs in this
checkout: post-merge workflows (`pull_request: {types: [closed]}`), jobs and steps gated to another
event, steps in a consumer directory outside the checkout, a second checkout's scripts, lines
inside a quoted argument, and composite actions only release workflows use. Before the change those
accounted for 15 of the 128.

Not verified here: `mise lock`, because mise-versions.jdx.dev is blocked and the GitHub API is
scoped to this repository, so `mise.lock` is still not committed (task-runners.md R5); and the
`stage.sh` path end to end, which the new CI step "The Cloudflare preview build stages this
repository's self-report" runs on the pull request.

Open Code Review of the first candidate found:

- **A recovered release would break.** mise.yml's release smoke checks out the recovered release's
  own commit, which can predate `check:mise:release`. That case now keeps the direct
  `check-mise.py` call in a step gated on `inputs.release-sha != ''`. `ci-calls-tasks` leaves such
  steps out, because a pull request sets no inputs.
- **Release builds were untested off Linux.** cargo-dist's release builds run
  `build-embedded-ui`, which now uses mise tasks, on Windows and macOS. The new job
  `embedded-ui-portability` runs that action on Windows, Intel macOS and ARM macOS before a release
  does (task-runners.md R3).
- **The quote reader could hide every later line of a script.** Heredoc bodies, `$'...'` and
  an unclosed quote did this. They are now handled. A second review found the first heredoc fix
  also matched `<<` inside quotes, as in GitHub's `echo "name<<EOF" >> "$GITHUB_OUTPUT"` idiom,
  and `$((1<<x))`. It now reads `<<WORD` only outside quotes where a redirection can start, and
  counts every line when a heredoc never closes.
- **Three smaller fixes:**
  - A second checkout's path is stripped as a prefix, so a hidden directory such as `.harness`
    still matches.
  - `check-reference-cli.py` fails when `seikika test` exits non-zero.
  - `stage.sh` reuses a populated `SEIKIKA_CI_TOOLS`.
