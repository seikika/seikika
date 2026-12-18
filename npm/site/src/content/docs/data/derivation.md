---
title: Server derivation reference
description: Look up server refresh modes, reuse keys, counters and invalidation rules for local and federated portals.
availability:
  requires: [distributed-inputs]
---

Derivation turns a complete input snapshot into entities, relationships,
scores and desired permissions. Only the [server snapshot loop](https://github.com/seikika/seikika/blob/main/crates/seikika-api/src/state.rs)
reads `SEIKIKA_DERIVATION`. Restart to change modes.

| Value | Calculations | Served result |
| --- | --- | --- |
| Unset or `full` | Full | Full |
| `verify` | Candidate and full | Full |
| `incremental` | Candidate | Candidate |
| Unknown | Warning and full | Full |

This setting leaves SQL readers, one-shot reports, CI jobs and portable
dataset bytes unchanged. In `verify` and
`incremental` each loop keeps one previous generation in memory.
A restart starts cold. A new manifest allocation forces full computation
even if its bytes match. A waiver can lapse outside those bytes.

## Reuse keys

| Group | What must match |
| --- | --- |
| `mappings` | Kind, expanded rule positions and entire record, including source, external ID, observation time and payload |
| `computed` | Entity ID, kind, merged fields after authority, ordered inbound IDs by relation and each source's fields before computation |
| `outputs` | Entity ID, kind and final fields including computed values |

Outputs cover local scorecards, tuple expressions and action options.
The engine compares serialized records and fields, preserving signed zero. Failures can also match. Diagnostics follow current traversal order.
Removed entries drop out. A version number alone can't establish a match.

Every refresh rebuilds identity, precedence, routing, authority, relationships,
aggregate scores, comparisons and campaigns. Federation still composes
current child views. The engine assembles the entire desired permission
set before publication. A local hit can coincide with a fleet score change
or a revoked permission elsewhere in the [same refresh](https://github.com/seikika/seikika/blob/main/crates/seikika-derive/src/incremental/tests.rs).

## Verification and counters

The `incremental derivation` log entry includes a `report`. Each group
has `total` and `reused` counts. Even with JSON logs the report is
debug text such as `mappings: Work { total: 3, reused: 1 }`. Its layout
can change between builds. One group can contain several expressions.
Subtract `reused` from `total` to count groups evaluated by the candidate.
For example, `total=3` and `reused=1` means two groups ran.

Verification compares internal structure, including routing and edges,
and serialized bytes using one UTC date. A mismatch discards the
candidate cache and bypasses it until restart. A bypass provides no
evidence of agreement. See [verification and rollback](/data/refresh/).
