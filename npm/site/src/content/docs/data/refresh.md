---
title: Test incremental refreshes on one server
description: Compare full and incremental calculations on an isolated replica, measure latency and memory, and recover after a bad permission change.
availability:
  requires: [distributed-inputs]
---

Measure how long the server spends reading the database and how long it spends calculating fields and scores. This procedure can save repeated calculations. Each refresh still reads a complete snapshot, so investigate the store first if reads account for most of the delay.

**Isolate the replica before starting it.** A replica sharing a Postgres
store can publish permissions for the entire fleet. Use a disposable
store and isolate external effects, including permission publication.
You need control of the process and access to its logs.
[Try the three-service exercise](/data/changes/) to practice locally.

## Establish a baseline

Use the same manifest, data scale and permission rules as production.

1. Start with `SEIKIKA_DERIVATION=full`. Record refresh latency and peak
   memory for an initial load, a small edit, a deletion and a bulk replacement.
2. After each change, check the snapshot version. Record the affected fields,
   local and aggregate scores and expected permission changes. Test an
   allowed operation and a denied one.
3. Restore the fixture before each run. Keep the workload, server build
   and campaign dates the same.

## Compare both calculations

Set `SEIKIKA_DERIVATION=verify` and `RUST_LOG=info` in the service
environment and restart. The server runs both calculations on the same
inputs and serves the full result. Repeat the baseline sequence.

Match the write to the log before interpreting the counts. In the
[local exercise](https://github.com/seikika/seikika/blob/main/examples/input-workers/refresh.py)
one edit produced the following sequence.

| Step | Value to match |
| --- | --- |
| Write `false` to the API's `active` field | The response gave `input_version = 2`. |
| [Read the entity](/users/api/) | `min_snapshot=2` waited for version 2 or later. |
| Find `incremental derivation` in the log | The entry for `version = 2` included `mismatch: false` and `bypassed: false`. |

Use the version from your own write. A newer read alone can't confirm
that the server verified the edited snapshot.

**Stop if the entry is missing or either flag is true.** An older build
can ignore the setting. A mismatch disables reuse until restart.
Preserve the build, manifest, ordered edits and sanitized logs privately.
[Investigate before restarting](/data/diagnose/#handle-a-server-mismatch).

When every comparison agrees, use the [counter reference](/data/derivation/)
to see where work was saved. Compare with the [three-service result](/data/changes/#read-the-second-refresh)
only if you're using that fixture.

## Measure the candidate alone

Set `SEIKIKA_DERIVATION=incremental` and restart the isolated replica.
It now serves the incremental result directly. Repeat the baseline
sequence and check the same fields, scores and permissions. Confirm
that deleting a service removes its permissions.

Compare latency and peak memory with `full`. The server can hold both
old and new results during a refresh. Verification timings include both
calculations. Enable reuse in production only if results agree and the
savings justify the memory cost.

If you suspect an incorrect permission change, follow the recovery steps
below. For an ordinary rollback, set `SEIKIKA_DERIVATION=full` and restart.
Repeat a known edit and check the score, an allowed operation and a denied
one. No storage migration is required.

## Recover after a suspected incorrect publication

A restart alone may leave stale permissions in a shared store.
[Postgres can reuse the publication](https://github.com/seikika/seikika/blob/main/crates/seikika-store/src/pg.rs)
for the same input version and manifest.

1. Isolate affected readers and permission consumers. Pause all publishers
   and keep incremental writers out of the store.
2. Follow your access incident procedure. Confirm the correct policy and
   a new approved input version before starting a fresh process in `full`
   mode. Its first publication must install the complete desired set.
3. Verify the new snapshot and permission set, including removals. Test
   actual allowed and denied operations before restoring traffic.
   A [change of policy](/operators/access/#roll-out-a-shared-policy-on-postgres)
   also needs its own rollout.
