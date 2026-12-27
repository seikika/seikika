---
id: D01MATYNC7QKF9R8R61Z5H7RN70
decided: 2026-12-27T05:20:00Z
---

# A portal remembers what each entity scored, by day, and counts it for the reader

## Context and Problem Statement

This is operator work, top-down, about the box: remembering. It builds the first part of the history store in
[dashboards.md](../design/dashboards.md). It was decided in a coding session and awaits the owner's review in the pull
request.

**Problem.** A served portal shows results as they are now. Whoever runs a campaign cannot see whether it moves, and the
owner of a service cannot see on which day it lost its level. Soundcheck and Tech Insights keep such a history.

## Decision Outcome

**Decision.** A portal with Postgres records the level, the rule outcomes and the owner of each entity on each
scorecard. A result that stays is one row, and a day has one row at most: the last result of that day in UTC.
Recording waits until every source was read once. `history.days` sets how long results are kept: 400 days when it is
left out, and 0 records nothing.

Nothing is counted when it is recorded. A read counts the entities that the reader may see now, with the same
permissions as the scorecard. A campaign's history applies the campaign as it is defined now to the recorded results.

## Consequences

**What follows from it.** An entity that left the catalog is in no count, also for the days when it was there. Two
readers can see two different curves, as they see two different scorecards. Days before recording began are not shown.
Fact values are not recorded, and a change of a rule is not marked in the curve.

## Considered Options

**Alternatives.** Daily totals for each scorecard are smaller. They would tell every reader how many entities exist that
they may not see, or need a total for each set of permissions. A row for each entity and day would store mostly
repetition. An external metrics system knows nothing of who may see an entity.

## Confirmation

**Evidence.** `history_counts_only_what_the_caller_may_see` asks as an owner, a guest and someone without access.
`a_result_is_recorded_once_until_it_changes` covers storage and expiry on Postgres.

**Reopen** when the curve of a removed service is needed, when a day is too coarse, or when the table grows beyond what
the database is given for it.
