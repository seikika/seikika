---
date: 2026-12-28
---

# The third maintainer retrospective


This round compared GitHub Actions with the [second round](2026-12-27-the-second-maintainer-retrospective.md)
and worked through what seven reports from sessions had listed since then.

## Did the last round's fixes hold?

`scripts/retro.py --days 1`, read at 05:45 UTC.

| Measure | 27 December | 28 December |
|---|---|---|
| Workflow runs that ended | 949 | 963 |
| Failed runs | 51 | 42 |
| Failed jobs | 91, taking 505 runner minutes | 109, taking 427 |
| Failed jobs whose log shows an exhausted API quota | 13 | 0 |

Most failed ci.yml runs now belong to Dependabot (12 of 22) and to the release pull request (7). Two
belong to sessions' branches and one to main. Another
session fixed much of what had been reported, on main: #971, #976, #987, #991 and #997 closed 12 friction
issues.

## What was fixed

| Pattern | Cost | Now |
|---|---|---|
| The `report-states` check stopped at its limit of 300 seconds on a slow runner. It passed in 182 to 277 seconds the same day (#979) | A failed job and a rerun, about 35 minutes | The step has 600 seconds and the `ui` job 30 minutes |
| Dependabot raised a version for `fuzz/` in the root `Cargo.toml` without the root `Cargo.lock` (#895) | 14 failed checks on each of its rebases | It changes only the lockfile of `fuzz/` |
| `ci-local.py wait` named a failed step only in the call during which it failed | A reader who missed that call saw "1 failed so far" | Each call names them, with the log |
| `ci-local.py start --step TEXT` left out steps that the chosen one needs | A failure reported that was not there | It counts what it leaves out and suggests the whole job |
| A repeated round started with 16 GB free and ended with 4 | `start --failed` had no room | It asks for 15 GB |
| A session's checkout lacked the tag of a release published since it began, so `ci-local.py` failed four steps of the docs site with "Needed a single revision" | Found in this round's own check | A round fetches the tags first, as CI's checkout does |
| When one step of the self-portal job failed, seven later ones said "missing or invalid input" | Eight failures to read for one fault | The message says to look at the step that writes the input |

## Why a pull request starts over when main moves

The ruleset of main requires an up to date branch and `merge-readiness`. The effort's pull request #833
lost three full rounds, of 56, 71 and 65 minutes, when #963, #953 and #968 landed first. #963 and #968
changed decision records, and `ci-changes.py` selects no path-gated job for them.

| Option | What it saves | Cost and risk |
|---|---|---|
| A merge queue | No restarts: the queue tests the merge itself, in order | One more full run for each merge. `ci.yml` must also run on `merge_group`, and its steps that read `github.event.pull_request` need another base. GitHub does not apply code scanning merge protection to queue groups |
| Drop the up to date rule | All restarts, without a code change | Two pull requests that pass alone can break main together. This happened to a push here on 26 December. The publishers still require a green run of the exact commit |
| Keep results of path-gated jobs whose inputs did not change | The longest jobs, but `rust` and `rust-self-portal` run on every change and take 13 to 16 minutes | More logic in the check that guards main, and no help when code landed, as with #953 |

Changing the rules of main is the owner's decision, so this round changes none of them.

GitHub's description of a queue:
<https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue>
and
<https://docs.github.com/en/code-security/concepts/code-scanning/merge-protection>.

## What was checked

A local round of the jobs `rust`, `rust-self-portal`, `rust-workspace` and `pages` on `90794324`, over the
effort branch at `0b1f072c`: 68 steps passed and 5 failed. Four came from the missing release tag. After that
fix, `start --failed` on `8e19840c` passed them all.

The fifth is the shell suite: its two Helm chart tests need `helm`, which this session cannot download. The
other 92 tests pass. The other jobs did not run, among them `ui`, whose new time limits only GitHub can
exercise. The Dependabot setting takes effect with the first update after it reaches main. GitHub's
[reference](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference)
lists `lockfile-only` and support for Cargo.
