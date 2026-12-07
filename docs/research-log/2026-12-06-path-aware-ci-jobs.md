---
date: 2026-12-06
---

# Path-aware CI jobs

**Pull requests now skip the gated `ci.yml` jobs whose inputs did not change (D01M96TKCBNA3SX4678JFVTJXWF).
Replayed over the last 150 merges to main, the selector would have skipped on average 8.7 of 15 gated
job slots, about 11.4 of 28.8 gated runner-minutes per pull request.** 26 of the 150 merges would
have run no gated job at all.

**The queue it relieves.** PR #445's workflows started 33 jobs. The ones that ran took about 76
runner-minutes: ci 55, CodeQL 15, Pages 5, mise 0.8 and Release 0.3; 3.1 of those were macOS and 1
Windows. With six pull requests open on 2026-12-06, each had 9 to 24 jobs queued at once, and the
median wait for a runner was 2 to 6 minutes per job. Alone, #437's jobs waited about 0.1 minutes.
Rulesets require only `merge-readiness` and CodeQL's code scanning results, without the strict
up-to-date policy, so merges do not force re-runs.

**How the replay was made.** For each first-parent commit of `origin/main`, `Repository.select` ran
on `git diff --name-only C^1 C`, with ci.yml and mise.toml read at `C^1` and `C`. Crate dependencies
and package includes were read from the current checkout. Durations are #445's warm-cache job times:
crates-archives 3.3, otel-testbed 1.4, go-sdk 0.4, github-connector 0.6, acceptance 3.8,
gitlab-acceptance 5.9, report-action 0.3, scale-gate 3.4, reference-portal 0.2, ui 6.0, the three
embedded-UI runners 2.8, typescript-builder 0.2 and pinned-release 0.5 (estimated).

| Job | Runs on (of 150) | What selects it |
|---|---|---|
| acceptance | 114 | any crate, the embedded UI, examples and the packages they include |
| ui | 111 | npm, crates (module coupling), the report-states and module-coupling routes |
| gitlab-acceptance | 108 | the 17 crates its six binaries build from, examples, GitLab scripts |
| crates-archives | 104 | any crate, the embedded UI |
| report-action | 103 | any crate, `actions/`, the starter portal, README.md |
| otel-testbed | 100 | the 13 crates seikika-cli and the GitLab connector build from |
| github-connector | 52 | its 5 crates, the GitHub emulator |
| embedded-ui-portability | 52 | the npm workspace minus the site, build-embedded-ui |
| scale-gate | 50 | seikika-derive's 4 crates, scale-gate.py |
| reference-portal, pinned-release, typescript-builder, go-sdk | 9 to 13 | their own directories |

Before following ci.yml job by job and mise.toml task by task, the replay selected far more: 35 of
the 150 merges edited ci.yml, and that version re-ran every job for each of them. With whole-workspace
crate patterns instead of dependency closures, scale-gate ran on 81 and github-connector on 83.

**Release.** cargo-dist 0.34.0 (the pinned, checksum-verified binary) generated `release.yml` with
and without `pr-run-mode = "skip"`, both with `allow-dirty` removed in a scratch worktree. The only
difference was the `pull_request:` trigger, so this change removes that one line from the
hand-patched file. `dist plan` still passes, and mise.yml's smoke job keeps running `dist plan` on
each pull request.

**Checks run.** `mise run test:ci-changes` (29 tests), `mise run check:tasks`, `mise run check:yaml`,
actionlint 1.7.12 and zizmor 1.32.0 on ci.yml and codeql.yml, ruff 0.14.0, and
`scripts/check-generated.sh`. The baseline gained the two new tasks at gold. `cancels-superseded-runs`
now passes for codeql.yml and release.yml. actionlint's shellcheck notes on release.yml are
unchanged from main.
