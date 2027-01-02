---
title: Server derivation reference
description: Look up SEIKIKA_DERIVATION modes, the work each counter measures and the conditions for reusing a previous result.
availability:
  requires: [distributed-inputs]
---

After a refresh, the portal turns a complete snapshot into entities, relationships, scores and the permissions that should apply. This is **derivation**.

If a group of expressions still has the same inputs, an incremental calculation can reuse its last results. The distinction matters when a small change triggers a costly refresh.

Only the [server snapshot loop](https://github.com/seikika/seikika/blob/main/crates/seikika-api/src/state.rs)
reads `SEIKIKA_DERIVATION`. Restart to change modes.

| Value | What the server runs and serves |
| --- | --- |
| Unset or `full` | Runs and serves the full calculation. |
| `verify` | Compares both calculations and serves the full result. |
| `incremental` | Runs and serves the incremental calculation. |
| Unknown | Warns, then runs and serves the full calculation. |

This setting leaves SQL readers, one-shot reports, CI jobs and portable
datasets unchanged. In `verify` and `incremental` each loop keeps the
previous results in memory. Restarting clears them. Loading a new
manifest object forces full computation even if its bytes match.
A waiver can lapse without changing those bytes.

## Reuse keys

A **reuse key** contains the inputs that must match for a group of
expressions to reuse its previous result.

| Group | What must match |
| --- | --- |
| `mappings` | Kind, expanded rule positions and entire source record, including source, external ID, observation time and payload |
| `computed` | Entity ID, kind, merged fields after applying authority rules, ordered inbound IDs by relation and each source's fields before computation |
| `outputs` | Entity ID, kind and final fields including computed values |

Outputs cover local scorecards, permission tuples and action options.
The engine compares serialized records and fields, preserving signed zero.
It can reuse a failed evaluation too. Diagnostics follow the current
traversal order. Removed entries drop out. A version number alone can't
establish a match.

Every refresh rebuilds identity, precedence, routing, authority, relationships,
aggregate scores, comparisons and campaigns. Federation still combines
current child views. The engine assembles the entire desired permission
set before publication. A service can reuse its local outputs while the
fleet score changes or another service [loses a permission](https://github.com/seikika/seikika/blob/main/crates/seikika-derive/src/incremental/tests.rs).

## Verification and counters

The `incremental derivation` log entry includes a `report`. Even with JSON
logs, this field contains diagnostic text whose layout can change.
Here is an excerpt from the [three-service edit](/data/changes/).

```text
computed: Work { total: 3, reused: 1 }
```

Subtract `reused` from `total`. The server evaluated two groups of computed
fields, one for the API and one for its database. It reused the result for
Docs. Count mapping groups by source record and expanded rule, and
computed and output groups by entity. A group can contain several
expressions. These counts measure work in the incremental calculation.

Verification compares internal structure, including routing and edges,
and serialized bytes using one UTC date. A mismatch discards the
incremental cache and bypasses it until restart. A bypass means the server
skipped the comparison. See [verification and rollback](/data/refresh/).
