---
date: 2027-01-02
---

# The eighth maintainer retrospective

Procedure: [maintainer-retrospectives.md](../design/maintainer-retrospectives.md). Window: 24 hours up to 2027-01-02 05:43 UTC.

## Evidence

`mise run retro:evidence -- --days 1`: 176 runs ended. 9 failed, with 16 failed jobs and 163 runner minutes. The day
before had 8 failed runs and 8 failed jobs.

| Failed runs | Cause | Kind |
|---|---|---|
| 3 | The release pull request waits for renewed reviews | the gate works |
| 3 | Faults of one feature branch, repaired there | the checks worked |
| 2 | Dependabot and the pinned Backstage engine ([1048](https://github.com/seikika/seikika/issues/1048)) | known |
| 1 | M3 acceptance, "the retries were left waiting", in the merge queue | random |

The fixes of the [sixth](2026-12-31-the-sixth-maintainer-retrospective.md) and
[seventh](2027-01-01-the-seventh-maintainer-retrospective.md) rounds still wait in one pull request. The M3 failure is
the one that the sixth round fixed there. It put #1083 out of the merge queue.

## The DataFusion speed gate depends on the machine

`check:release-build` compares four programs with release 0.22 under four parallel callers. A session saw
`completeDataFusion: concurrent p95 regression` on unchanged main, after a job of 24 minutes.

The first guess was that another lane of the local round slowed it down. Measuring showed the opposite. This used the
same calls, windows and rule, on four cores:

| Machine | Tries that fail | Median window p95: 0.22, SQLite, DataFusion |
|---|---|---|
| Idle | 6 of 12 | 30.7, 33.4, 34.8 ms |
| Two busy loops beside it | 0 of 8 | 70.1, 67.1, 67.1 ms |

DataFusion costs about 4 ms more for each batch. That is over the limit of 10% where a call takes 31 ms, and under it
where a call takes 70 ms, as on GitHub's runners. Their last four runs had 1 to 4 lost windows, and 6 fail.
The [SQL remediation log](2027-01-01-sql-remediation.md) had measured this cost and accepted it.

| What | Where |
|---|---|
| A local round leaves this comparison to GitHub, and names the reason. It still builds, measures sizes and tests | `REMOTE_STEPS` in `scripts/ci-local.py` |
| The limit itself is a choice for the owner of the SQL engines | [Issue 1096](https://github.com/seikika/seikika/issues/1096) |

## Already fixed by others

Edits of `ci.yml` no longer outdate the release timing review
([1065](https://github.com/seikika/seikika/issues/1065)). #1086 bound it to the jobs that it measures.
