---
date: 2026-12-30
---

# The fifth maintainer retrospective

This round compared GitHub Actions with the [fourth round](2026-12-29-the-fourth-maintainer-retrospective.md),
read the latest transcripts of five other sessions, and measured the merge queue after its first day.

## Did the last round's fixes hold?

`scripts/retro.py --days 1`, read at 05:45 UTC. #1025 reached main at 14:49 UTC on 29 December, and #1042
at 00:48 UTC on 30 December.

| Measure | 29 December | 30 December |
|---|---|---|
| Workflow runs that ended | 248 | 488 |
| Failed runs | 21 | 39 |
| Failed jobs | 54, taking 137 runner minutes | 43, taking 265 |
| Failed jobs whose log shows the machinery failing | 0 | 3, all HTTP 5xx |

- No pull request has lost an ARM Mac build since #1025, because none runs there.
- Jobs waited a median of 14 to 29 minutes for a Linux or Windows runner between 12:00 and 17:00 UTC, and
  7 minutes or less in the hours after that. Fewer changes were open then too, so the Dependabot setting is
  not the only cause.
- Dependabot pushed its open pull requests once more in the 75 minutes after #1025. It has not since, although
  main moved seven times.
- `test:rust:receipts` failed three more runs before #1042. None has failed since.

## Is the merge queue helping?

Yes, now that it no longer waits for Macs. It merged 22 pull requests between 05:21 UTC on 29 December and
01:35 UTC on 30 December.

| Joined the queue | Merged | From joining to main |
|---|---|---|
| Before #1025 was in main | 17 | 88 to 279 minutes, and 351 for #1025, which was taken out and fixed |
| After | 5 | 27, 29, 32 and 56 minutes, and 170 for #1040, which got no Intel Mac |

| Entry whose run failed | Why |
|---|---|
| #1025 | A real conflict: #1024 had just made a rule that #1025 broke. Both were green alone |
| #1031 | It was tested on top of #1025. It passed when tested again |
| #1021 | No ARM Mac |
| #1040 | No Intel Mac |

| `ci` on main | Runs | Red | Causes |
|---|---|---|---|
| 22 to 29 December, before the queue | 76 | 14 | No ARM Mac in 13. The other failed on the random receipts fault and on M3 acceptance |
| Since the queue | 22 | 3 | No ARM Mac in all three, and the random receipts fault in one |

So the queue stopped one broken main in its first day. It also ended the work of updating a branch each time
main moves. Broken combinations were rare before it: most red runs on main had no machine.

Main then runs the same commit again, for about 125 runner minutes a merge. That stays. Only main's run fills
the caches that pull requests read, and only main builds on macOS.

## What was fixed

| Pattern | Cost | Now |
|---|---|---|
| GitHub gave no Intel Mac to three of the 85 `embedded UI (macos-15-intel)` jobs of 29 December that no newer run replaced | #1040 waited 94 minutes for a run that then failed | Main alone builds on macOS. A pull request still builds on Windows. In four days the Intel build failed in four runs, and the Windows build failed in each of them |
| Dependabot's security update of `minimatch` fails | A failed run, and an open advisory for versions below 11.0.25 | Two overrides held an exact version, and one named a version that is no longer installed. Both now give a range and match any version of the parent |
| `retro:evidence` stopped at one HTTP 502 among hundreds of calls | This round had to start it again | It tries a server error three times |
| Two sessions source a private `/tmp/env.sh` in every command, although `ci-local.py exec` sets the same | Each new session writes the file again | `python3 scripts/ci-local.py env` prints those settings as `export` lines |

## What was left

- `prepare (macos-15)`, which builds the ARM Mac archive for the next release, got no machine in nine of the ten
  attempts of 29 December that no newer run replaced. The newest candidate has its archive. A
  release can retry a job that got no machine, but it may have to wait.
- The release pull request failed five `rust-self-portal` runs on reviews that main had outdated. That is the
  gate working. One review was found only after the others were renewed, because it goes stale only with the
  new version number. The preflight in [RELEASING.md](../RELEASING.md) finds it, if it is run on the release branch
  merged with main.
- Dependabot fails on `experiments/backstage-templates/engine` at each change of its lockfile. The pinned
  Backstage packages do not admit the fixed versions (#1048).

## What the numbers do not show

Only the most recent pages of the transcripts were read. Five entries are few to judge the queue's time by,
and they came at a quiet hour. Whether Dependabot can now update `minimatch` shows only at its next run.
