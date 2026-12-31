---
date: 2026-12-31
---

# Third independent review of the public contracts

18 of the 20 [public contracts](../design/public-contracts.md) were assessed again on commit
`7dc12c3a1`, after [fourteen breaks got a test](2026-12-31-fourteen-more-breaks-that-the-tests-now-catch.md).
The reader is the same agent (Claude Opus 5.6) as in the
[second review](2026-12-31-second-independent-review-of-the-public-contracts.md) and wrote neither the
catalog, the rubric nor the tests. Entity IDs and package pins are still left out.

## Result

No contract passes all five criteria. Manifest, assessment files, portable datasets and rule
expressions fail only the two that wait for a decision on what may change and how users hear of it.

| Criterion | Pass | Fail | Second review, same 18 |
| --- | --- | --- | --- |
| The promise is clear | 1 | 17 | 1 passed |
| Visible behavior is listed | 16 | 2 | 7 passed |
| A break would be caught | 7 | 11 | 2 passed |
| Change has a path | 11 | 7 | 11 passed |
| Change is announced | 1 | 17 | 1 passed |

The rubric's new stopping rule was used: a gap that only an unusual file or caller would meet is a
remark. Specifications hadn't changed, so the first and the last criterion kept their verdicts.

## New breaks

Each change was made in the code, the listed release checks that could see it were run, and the change
was reverted.

| Contract | Change | Caught |
| --- | --- | --- |
| Manifest | The last connector in `sources` wins | yes |
| HTTP API | A page never names the next one | yes |
| Rule expressions | `lowerAscii` answers as `upperAscii` | yes |
| Connector protocol | Up to nine commands at once in place of one | no, only by the hub's unit tests |
| Command line | `get`, `query` and `score` exit with 0 when the portal refuses | no |
| Deployment settings | `SEIKIKA_CONNECTORS=off` is ignored | no |
| Metrics | `seikika_connector_lag_seconds` in milliseconds | no |
| GitHub steps | Mode `ci` no longer passes `--ci` | no |
| GitHub steps | The input `skip` is ignored | no |
| Agent tools | `search` returns 10 entities in place of 20 | no |
| Assessment files | An outdated review counts as current | no |

The last two are remarks and not fails. The promise on tools doesn't name default sizes, and a unit
test that isn't listed asserts that an outdated review is stale. For the other "no" rows, tests that the
contracts don't list were not run.

Turning off the last part of the report step was repeated, and the new test caught it. The other breaks of
the second review were not repeated here. The new assertions for them were read.

## What the remaining fails need

- **Four have no release check at all:** access models, Backstage compatibility, page extensions and
  surface programs.
- **Two are as before:** a reserved field can go in a minor release, and the rollback script reads
  components only.
- **Five need one more assertion each:** the rows above for the connector protocol, commands, settings,
  metrics and GitHub steps.
- **Two behaviors are not listed:** the 200 entities of a page in the Backstage API, and the 15 seconds
  in which a surface program has to report its port.
