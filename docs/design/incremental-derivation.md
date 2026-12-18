# Reusing derivation work during portal refresh

**Status — Opt-in server optimization.** The box recomputes the complete snapshot
by default under [D37](../decisions/D01M7V8P2VM0000000000000000.md).
Check the [server build](data-maintenance.md) and its verification log
before relying on reuse.

A native edit to one service can change a dependent's score and revoke a permission.
The server still needs a consistent catalog and a complete set of desired permissions.
It can reuse the results of CEL expressions whose inputs stayed the same.

## Try it on one server

1. Set `SEIKIKA_DERIVATION=verify` in the server environment and restart the process.
   For each refresh the server runs both engines against the same input snapshot and
   serves the full result. Compare the `incremental derivation` log entries across an
   initial load, a sparse update, a deletion and a bulk replacement. The first load is cold.
2. Check `report` for `mappings`, `computed` and `outputs`. Each has `total` and `reused`
   counts of evaluation groups. A group can run several expressions. On a mismatch,
   verification logs an error, discards the candidate cache and bypasses it until
   restart. Investigate a mismatch before enabling direct reuse.
3. Set `SEIKIKA_DERIVATION=incremental` and restart to serve the candidate directly.
   Compare refresh latency and peak memory with `full` on the same workload.
   Verification runs both pipelines, so its timings include both.
4. Unset the variable or set it to `full` and restart to roll back. An unknown value
   also selects full recomputation. There is no storage migration.

The [sparse edit test](../../crates/seikika-derive/src/incremental/tests.rs) changes a
native value on one of three services. The refresh reuses all three mappings. It
reevaluates computed fields and local outputs for the changed service and its inbound
consumer, reusing both groups for the third. The third service's fleet score still
changes. A revoked tuple disappears from the desired set.

## Invalidation rules

Each snapshot loop owns one engine and retains one previous generation in memory.
A new loop starts cold. The engine retains the immutable manifest for its lifetime.
A call with another manifest allocation uses the full pipeline, even when serialized
manifest bytes agree. The loader can mark a waiver as lapsed outside those bytes.

| Reusable group | Inputs required for a hit |
| --- | --- |
| Mapping | Same kind and expanded rule positions and complete record bytes, including source, external ID, observed time and payload |
| Computed fields | Same ID, kind and merged fields after authority, same ordered inbound IDs by relation name and unchanged source fields before computation |
| Local scorecards, tuple expressions and action options | Same ID, kind and final fields, including computed values |

The engine compares exact JSON bytes for records and entity fields, preserving numeric
representations such as signed zero. It checks pre-computation fields once per source.
The source ID list survives renumbering when another entity appears or disappears.
Mapping and computation failures follow the same rules as successful values. Diagnostics
are emitted in the current traversal order. Entries absent from the new snapshot fall out
of the cache. A version number alone never authorizes reuse.

The pipeline rebuilds identity, precedence, record routing, authority, relationships,
aggregate cards, comparisons and campaigns on every refresh. It assembles the complete
tuple set before the existing permission publication step. Verification compares both
structural equality, which includes internal record routing and inbound edges, and
serialized bytes. Both runs share a single UTC date for campaigns, even across midnight.
No decision cache, caller permission or publication fence is bypassed.

## Scope and cost

The store still supplies a complete snapshot. Reading and merging inputs, comparing
keys, cloning outputs and rebuilding global results all cost work. A refresh can hold
the old and new caches at once, including record data, entity fields and inbound IDs.
Small portals and bulk replacements may see little benefit. The counts measure skipped
evaluation groups. They cannot establish a speedup or the threshold for a new engine
in the [incremental computation design](./incremental-computation.md).

Only the server snapshot loop reads the setting. One-shot reports, SQL readers and
CI retain their existing behavior. Separate portals use separate caches. Federation
composition still evaluates the current child views, including removals and conflicts.
The interchange format, snapshot tokens and permission publication protocol stay
unchanged. Any new CEL input must join its group's key or force reevaluation.

## Sources

- [Pipeline and reference engine](../../crates/seikika-derive/src/lib.rs) and [incremental engine](../../crates/seikika-derive/src/incremental.rs)
- [Server refresh and publication](../../crates/seikika-api/src/state.rs)
- [Generated transitions and reversals](../../crates/seikika-derive/tests/properties.rs)
  and [federation, invalidation and verification tests](../../crates/seikika-derive/src/incremental/tests.rs)

Run `cargo test --locked -p seikika-derive --lib --test properties --test reference`
and `cargo test --locked -p seikika-api --lib incremental_refresh` to repeat the checks.
