---
date: 2026-12-29
---

# The fourth maintainer retrospective


This round compared GitHub Actions with the [third round](2026-12-28-the-third-maintainer-retrospective.md),
read the latest transcripts of the two other sessions at work, and followed the first entries of the
merge queue.

## Did the last round's fixes hold?

`scripts/retro.py --days 1`, read at 05:42 UTC.

| Measure | 28 December | 29 December |
|---|---|---|
| Workflow runs that ended | 963 | 248 |
| Failed runs | 42 | 21 |
| Failed jobs | 109, taking 427 runner minutes | 54, taking 137 |
| Failed jobs whose log shows an exhausted API quota | 0 | 0 |

Fewer runs ended, so the share of failed runs rose from 4% to 8%. All but one of the failed `ci` and `pages`
runs belong to Dependabot or to the release pull request. No `report-states` check ran out of time. Main fixed the four issues filed last
round: #1012 to #1014 with #1022, and #1015 with the merge queue (#1016).

## The merge queue's first entries

#1022 took 87 minutes in the queue and #966 took 108. The limit is 120. No job of theirs ran longer than 25
minutes. Most waited 20 to 49 minutes for a runner.

| Who used the runners from 23:00 to 05:47 UTC (`ci`, `pages`, `codeql`, `mutation`) | Jobs | Minutes |
|---|---|---|
| Sessions' and people's pull requests | 306 | 2166 |
| Dependabot | 283 | 2048 |
| Pushes to main | 69 | 437 |
| The release pull request | 53 | 334 |
| The merge queue | 35 | 280 |

Dependabot rebases its open pull requests when main moves under them. Each rebase starts every check again. #770,
#888 and #895 have been pushed again four to eight times, and none has been merged.

## What was fixed

| Pattern | Cost | Now |
|---|---|---|
| Dependabot's rebases fill the runners | 39% of the runner minutes, while other changes waited | `rebase-strategy: disabled`. The queue tests each change on the newest main, and `@dependabot rebase` updates one with a conflict |
| GitHub gave no ARM Mac to five of nine `embedded UI (macos-15)` jobs that waited for one | Each fails a pull request whose tests passed. #1021 waited over an hour for its rerun | Main alone builds on ARM. A pull request still builds on Windows and Intel Mac |
| The `current-release` rule read "The repository's latest release is 0.19.0", about Airbyte's repository, as a claim about Seikika | The release pull request #1008 failed `rust-self-portal` and `pages` twice | A version that belongs to another product is left out |
| `cargo test NAME` succeeds with "0 passed" for a name that matches nothing, and ends with "0 passed" when a later binary has no match | A session got "0 passed" several times before it ran the tests it meant | `mise run test:rust:quick CRATE --only NAME` shows only binaries that ran a test, and fails when none did |
| `check-generated.sh` called the template engine stale when its build failed for a missing npm package | This round looked for a change that was not there | It shows the build's error and names `pnpm install` |
| The two Helm chart tests failed in every local round on a machine without `helm`, because `ci-local.py` sets `CI` | Each round ended red, and each session had to find out why | They are skipped there, and still fail on GitHub if Helm is missing |

A second try inside the same run came first. On #1025 it also got no ARM Mac, after waiting 18 minutes each time, so
it was dropped. In the 50 newest `ci` runs the ARM build never failed when it had a runner.
Publishing still needs it to pass on main.

## What was left

- Dependabot's workspace update (#918, reported as #1029) cannot build the embedded UI: "Unknown portal entry import". It fails
  over ten jobs in each run.
- The queue's limit of 120 minutes is close. If entries still take over 100 once Dependabot is
  quiet, raise it.
- A session still sets up its tools from a private `/tmp/env.sh`, although `ci-local.py exec` does this.

## What the numbers do not show

The minutes come from `started_at` and `completed_at` of jobs that had a runner, among the runs created in
that window. Jobs still running are left out. Only the most recent pages of the two transcripts were read.
Whether Dependabot also stops rebasing the pull requests that are already open shows only after the setting
reaches main.
