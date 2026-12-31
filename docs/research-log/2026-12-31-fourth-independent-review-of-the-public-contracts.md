---
date: 2026-12-31
---

# Fourth independent review of the public contracts

On commit `b5c27b7d9`, 12 of the 21 [public contracts](../design/public-contracts.md) were assessed:
the 11 whose review was outdated after
[eleven breaks got a test](2026-12-31-eleven-more-breaks-that-the-tests-now-catch.md), and SQL queries
for the first time. The reader is the same agent (Claude Opus 5.6) as in the
[third review](2026-12-31-third-independent-review-of-the-public-contracts.md) and wrote neither the
catalog, the rubric nor the tests. Entity IDs and package pins are still left out.

## Result

No contract passes all five criteria. The counts include the seven reviews that were still current.

| Criterion | Pass of 19 | Third review, of 18 |
| --- | --- | --- |
| The promise is clear | 1 | 1 |
| Visible behavior is listed | 18 | 16 |
| A break would be caught | 7 | 7 |
| Change has a path | 12 | 11 |
| Change is announced | 1 | 1 |

The connector protocol now passes the third criterion, and the manifest no longer does. Its tests didn't
get worse. A new trial found a common setting that they don't cover.

## New breaks

Each change was made in the code and the listed release checks that could see it were run. All changes
were reverted.

| Contract | Change | Caught by a listed check |
| --- | --- | --- |
| Agent tools | A failed call has no `isError` | yes |
| GitHub steps | `exit-code` is always 0 | yes |
| GitHub steps | The report step ignores `working-directory` | no |
| GitHub steps | The output `verdict` is missing | no |
| GitHub steps | The output `baseline` is missing | no |
| Manifest | An hour in `freshness` counts as a minute | no |
| Command line | `-o json` of a read prints the entity one level deeper | no |
| Deployment settings | `SEIKIKA_STATE_DIR` is ignored | no |
| Deployment settings | `SEIKIKA_SESSION_TTL` is ignored | no, only by a unit test of the server |
| Deployment settings | `SEIKIKA_TOKEN_MAX_TTL` is ignored | no, and 0.21.0 doesn't have it yet |
| Metrics | `seikika_snapshot_lag_seconds` in milliseconds | no |
| Metrics | `seikika_snapshot_age_seconds` in milliseconds | no |
| Metrics | `seikika_recompute_seconds` in milliseconds | no |
| Connector protocol | A complete read removes nothing | no, only by the hub's unit tests |

The last row is a remark and not a fail, because the connector itself goes on working. The eleven changes
of the third review were not repeated. Their new tests were read, and those that a changed review relies
on were run on the unchanged commit.

## SQL queries

The command was used on the reference portal and on a portal with the kinds Service and Api.

- `catalog.services` holds the kinds Repository, Service and Component. The entities of kind Api were
  missing there without a word, and no page says so.
- A capture with version 2 or an unknown member was refused with exit status 2. So was a source file with
  an unknown member or type.
- A capture whose query gives other rows was refused with `replay differed from captured result`.
- An unknown table, column or function was refused by name.

Calling the command a preview settles names, dialect and saved files. It doesn't mention exit status, the
members of the JSON or the default limits.

## Where the rubric is unclear

It doesn't say how to judge a preview. `Can change in any release` answers whether a change may come. It
gives no time in which the old way works, so the last criterion fails for every preview. If that isn't
intended, the guidance needs a sentence. For example, a preview passes when its page says so, names its
parts and says where changes are listed.

## What the remaining fails need

- **Five have no release check at all:** access models, Backstage compatibility, page extensions, SQL
  queries and surface programs.
- **Two are as before:** a reserved field can go in a minor release, and the rollback script reads
  components only.
- **Five need a few more assertions:** the rows above for the manifest, commands, settings, metrics and
  GitHub steps.
- **One behavior is not listed:** what `catalog.services` holds.
