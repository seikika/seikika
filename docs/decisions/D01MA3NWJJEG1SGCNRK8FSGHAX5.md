---
id: D01MA3NWJJEG1SGCNRK8FSGHAX5
decided: 2026-12-18T04:23:00Z
---

# Reuse a private input snapshot across a portal tree

## Decision Outcome

Seikika maintainers own a private, same-build checkpoint at the input to
derivation. One operator controls the producer, the reader and the state
binding. Each node supplies its record and native snapshot, review inputs
and public child receipts. An application must still derive entities,
relations and decisions from the trusted local portal.

## Pros and Cons of the Options

Reusing a rendered report would lose native revisions and private fields
needed for evaluation. Expanding the [public observation contract](D01MA2HE135BKQ76GT8Q2Q7FKBG.md)
would grant a measurement producer authority over other sources.
Keep both v1 formats and the ordinary live path intact. The checkpoint is
a private handoff for offline reads. It grants no permission to write a
store, verify an action or speak for a child publisher.

## More Information

The [federation checks](../../crates/seikika-cli/tests/input_bundles.rs)
move a checkout, withhold restricted fields and reject changed descendants.
The [store tests](../../crates/seikika-cli/tests/store_bundle.rs) reject a reset
during collection. See the [design](../design/evidence-contract.md#reuse-a-private-portal-tree)
for the trust and freshness limits. Reopen on an unexplained difference,
a change of operator or a proposed guarantee across releases.
