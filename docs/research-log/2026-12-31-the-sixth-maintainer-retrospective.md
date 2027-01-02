---
date: 2026-12-31
---

# The sixth maintainer retrospective

This round compared GitHub Actions with the [fifth round](2026-12-30-the-fifth-maintainer-retrospective.md),
and read the latest transcripts of eight other sessions and the faults that threads had reported.

## Did the last round's fixes hold?

`scripts/retro.py --days 1`, read at 05:43 UTC. #1049 reached main at 03:20 UTC on 31 December.

| Measure | 30 December | 31 December |
|---|---|---|
| Workflow runs that ended | 488 | 137 |
| Failed runs | 39 | 7 |
| Failed jobs | 43, taking 265 runner minutes | 7, taking 93 |
| Failed jobs whose log shows the machinery failing | 3 | 0 |

- No pull request lost a macOS build. None runs there now.
- Dependabot's job for `minimatch` still ended as failed, but its log now says that no update is needed,
  because `minimatch` is no longer vulnerable.
- Three of the seven are the release pull request waiting for renewed reviews. That is the gate working.
- The other three are one new fault: M3 acceptance, on main.

## What was fixed

| Pattern | Cost | Cause | Now |
|---|---|---|---|
| M3 acceptance failed on main with "the retries were left waiting" | 3 of about 17 runs since 22:53 UTC on 30 December, 0 of about 35 in the day before | The test waits until a refused delivery is `pending`, then makes it due. A delivery is also `pending` between being queued and being claimed. A poll in that moment made the test go on too early, and the refusal then waited its full minute | It waits until the attempts have ended |
| M3 acceptance once stopped at step 12 and named no cause | One rerun | Two bare commands under `set -e` | Each says what is missing, and a failed run ends by saying that the step is above the logs |
| `live-replay` failed with "model-held-before native: request outcome" | 7 minutes in one session, 1 of 3 runs | That history ends on `finish`. The driver waited for verification to end only after `refresh` | It waits after `finish` too, if the target was healthy before the action |
| A round of `ci-local.py` used the caller's `seikika-facts` | 25 minutes, and 17 scores that were lower for no reason | It kept the caller's PATH, with the checkout's `target/debug` in it. Our own `ci-local.py env` puts it there | A round leaves `target/` directories out of the caller's PATH |
| `ci-local.py start` refused for want of disk | It cost this round a search for files to delete | It deleted the logs and build output of the last round, 7 GB here, only after that check | It deletes them first |
| `rust-rehearsals` got HTTP 404 for an artifact that the step before had uploaded | One red release pull request | Probably GitHub does not serve a new artifact at once | Three more tries within a minute, then the same error |
| The trusted publisher check in [RELEASING.md](../RELEASING.md) printed 0 for every crate | It read as "nothing is set up" just before a release | crates.io answers this request only for a signed-in owner | It asks for a token first, and says when crates.io refuses |

How the first and third were confirmed:

- A database trigger that delays the first claim by four seconds makes the old M3 test fail with the message
  from GitHub. The new one passes with the same trigger, and without it.
- With 24 copies of the history running at once, the old driver recorded `verifying` once, and the new one never.

The cause of the 404 is not confirmed. It was seen once.

## The merge queue

Eight pull requests merged and none was refused. Seven took 21 to 50 minutes from joining to main, and
#1049 took 100. It waited 41 minutes before its tests started. The queue tests two entries at a
time (`max_entries_to_build`), and two were ahead of it.

## What was left

- A quiet day has few runs, so fewer failures were to be expected. The rate fell too: 5% of the runs failed,
  against 8%.
- Each transcript was read for its latest part only.
