---
id: D01M9ZWZK2XX72EYER1X4DBZCXS
decided: 2026-12-16T17:04:00Z
---

# Reuse measurements inside one self-portal job

## Decision Outcome

**Share the expensive measurements for this checkout across independent evaluations.**
The maintainers own the publisher and reader together. The experiment runs with the
debug CLI and the repository's five selected coverage and lint jobs. Live collection
remains the default. Each independent measurement needs a fresh producer attempt.

The local report cache omits ignored inputs and tool changes from its key.
Sharing a rendered report would couple the root gate to tree publication policy.
Instead, check pinned records from a single trusted job before evaluating each policy.
An invalid required input stops collection. A staged observation cannot replace fresh
verification of an action.

## Decision Drivers

The private handoff may change with its reader. This decision grants no external
write or deletion authority and establishes no public producer format. Reopen
if sharing changes a verdict, loses provenance or crosses a trust boundary. A public
contract needs a separate decision based on interoperability and recovery trials.

## More Information

See the [pilot design](../design/evidence-admission.md) and
[regression tests](../../crates/seikika-cli/tests/evidence.rs).
