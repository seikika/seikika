---
id: D01MARYC7RH0AF66Y1XAKZE0K30
decided: 2026-12-26T10:30:00Z
---

# The database keeps 500 input versions, and readers wait for a publication by another instance

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request.

**Problem.** Two faults showed in rehearsals of production. Each change left a row in `input_versions`, and
each publication one in `snapshots`, for as long as the database lived. And while one of three instances
published a change, the other two refused reads for longer than the read was willing to wait: with a change
every half second, 15% of reads got a 503.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| How much history stays? | The newest 500 rows of each table, trimmed after every 250 versions. The published snapshot always stays |
| What refers to a trimmed version? | Records and native values keep its number. Migration 0011 drops the two foreign keys. Releases without the migration work with the result |
| What does a read do when another instance has published? | It wakes this instance, which computes the snapshot at once, and waits for it up to five seconds |
| May it be answered from the older snapshot meanwhile? | No. A permission may have been taken away in the newer one, and that holds at once |
| Is an instance that is catching up ready? | Yes, for up to 30 seconds. Otherwise each change would take every instance but one out of the load balancer |

## Considered Options

**Alternatives.** A setting for the number of rows has no known use, since nothing in the portal reads the old
ones. Partitioned tables or a scheduled job would add an operation for the operator to run. Postgres
`LISTEN` would tell the other instances sooner, but it needs a connection of its own on each and does not work
through a transaction pooler.

## Confirmation

**Evidence.** [The operations rehearsal](../../experiments/operations/README.md), checks `growth` and
`two_instances`.

**Reopen** when somebody needs older versions, such as for an audit of what the catalog said, or when readers
of several instances wait longer than a second at the 95th percentile.
