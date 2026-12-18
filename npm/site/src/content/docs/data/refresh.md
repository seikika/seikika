---
title: Verify faster refreshes on one server
description: Compare full and incremental results on a representative portal, measure the cost and roll back safely.
availability:
  requires: [distributed-inputs]
---

Use this procedure when a long-running server spends time reevaluating
unchanged records. If the expensive step is reading the database,
profile the store first. The [input planner](/data/plan/) covers
one-shot reports.

## Establish a baseline

Pick an isolated replica with the same manifest, data scale and permission
rules as production. Use a disposable store and isolate external effects,
including permission publication. You need control of the server process
and access to its logs. [Rehearse the edit locally](/data/changes/) if
you don't have a replica.

1. Start with `SEIKIKA_DERIVATION=full`. Record refresh latency and peak
   memory for a cold load, a small edit, a deletion and a bulk replacement.
2. Save the affected fields, local scores, aggregate scores and expected
   permission changes after each edit. Check the snapshot includes the write.
3. Restore the fixture before each run. Keep the same clock window for
   campaigns, the same workload and the same server build.

## Compare both calculations

Set `SEIKIKA_DERIVATION=verify` in the service environment, set
`RUST_LOG=info` and restart. Repeat the sequence. Look for
`incremental derivation` and compare `report` with the [mode reference](/data/derivation/).

For example, after [one native edit](/data/changes/) you should see
these numbers for the candidate.

| Group | Reused on first load | Reused after edit |
| --- | --- | --- |
| Mappings | 0 of 3 | 3 of 3 |
| Computed fields | 0 of 3 | 1 of 3 |
| Local outputs | 0 of 3 | 1 of 3 |

Require a log entry for the edited snapshot version with `mismatch: false`
and `bypassed: false`. An older build might ignore the variable entirely.
Stop if the entry is missing or either flag is true. Preserve the build, manifest, ordered
edits and sanitized logs in a restricted location. The server serves
the full result and stops trying the candidate after a mismatch.
[Investigate before restarting](/data/diagnose/).

## Measure the candidate alone

If verification agrees throughout, restart the replica with
`SEIKIKA_DERIVATION=incremental`. Repeat the baseline workload and compare
results, latency and peak memory with `full`. Verification itself pays
for both paths. Include busy periods when two generations fit in memory
only briefly. Check that removing a service also removes its permissions.

Move to production only if the savings justify the memory cost and all
results agree. A replica sharing a Postgres store can publish permissions
for the entire fleet. Test against an isolated store before allowing it
to publish. Each restarted process starts cold.
To roll back, set `SEIKIKA_DERIVATION=full` and restart. Repeat a known edit
and check its score and permissions. No storage migration is required.

## Recover after a suspected incorrect publication

A restart alone may leave stale permissions in a shared store.
[Postgres can reuse the publication](https://github.com/seikika/seikika/blob/main/crates/seikika-store/src/pg.rs)
for the same input version and manifest.

1. Isolate affected readers and permission consumers. Pause all publishers
   and keep incremental writers out of the store.
2. Follow your access incident procedure. Confirm the correct policy and
   a new approved input version before starting a cold process in `full`
   mode. Its first publication must install the complete desired set.
3. Verify the new snapshot and permission set, including removals. Test
   actual allowed and denied operations before restoring traffic.
   A [change of policy](/operators/access/#roll-out-a-shared-policy-on-postgres)
   also needs its own rollout.
