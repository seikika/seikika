---
date: 2027-01-01
---

# The seventh maintainer retrospective

Procedure: [maintainer-retrospectives.md](../design/maintainer-retrospectives.md). Window: 24 hours up to 2027-01-01 05:43 UTC.

## Evidence

`mise run retro:evidence -- --days 1`: 318 runs ended. 8 failed, with 8 failed jobs and 91 runner minutes. The day
before had 7 failed runs and 7 failed jobs.

| Failed jobs | Cause | Kind |
|---|---|---|
| 4, on a feature branch | faults of that branch, repaired there | the checks worked |
| 3, on the release pull request | two public pages scored worse after the version changed, repaired there | the checks worked |
| 1, macOS smoke test | a refused download of one crate | random |

The fixes of the [sixth round](2026-12-31-the-sixth-maintainer-retrospective.md) wait in the same pull request as
these, so whether they held is not known yet.

Transcripts of four threads and their friction issues showed where the time went: local rounds.

## What cost the most: a local round that fills the disk

In [issue 1077](https://github.com/seikika/seikika/issues/1077) and the transcripts of three other threads, sessions deleted folders by
hand during `ci-local.py` rounds, or lost a round to `free disk`. Five causes, each with its repair:

| Cause | Repair |
|---|---|
| Each job kept its `RUNNER_TEMP`, 1.6 to 4 GB for some, until the next round | A job that passed deletes it. A failed or cut job keeps it, because `start --failed` reads it |
| The test programs of the last round stayed while this one linked its own, about 9 GB here. `clean-target.py` ran only before the build, when none was replaced yet | When less than 32 GB is free, `start` deletes the programs of earlier rounds. Another commit links nearly all of them anew |
| The jobs of one round build the tests with different features, so a round also replaces its own programs | `clean-target.py` runs right after the first build, and once more when less than 8 GB is left. Then it waits until no step is running |
| `clean-target.py` keeps every library on purpose, so a checkout that outlives several versions grows (27 copies of one library here) | When too little is free, `start` deletes the old build itself if a full round then fits. It asked a person to do that before |
| A round that was killed left its server on port 18080, and the next M2 run failed on it | `start` and `stop` end every process that has the round's checkout as its `GITHUB_WORKSPACE` |

"Take-it-out" also left a copy of the repository (111 MB) in `/tmp` on every run. Now it deletes that copy.

## The score check that seems to hang

`check-generated.sh` was silent for minutes, and sessions killed it
([issue 1054](https://github.com/seikika/seikika/issues/1054)). `seikika report --timings` shows why it is slow: it
measures Rust coverage and builds the SDK docs (103 s beside a running round), which are real builds. Scoring
itself is not the cost. The script now says so before it starts.

## Left as an issue

- Each edit of `ci.yml` outdates one benchmark review ([1065](https://github.com/seikika/seikika/issues/1065)).
