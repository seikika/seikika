---
date: 2026-12-03
pr: 346
commit: 5bcf94ec61
---

# Federation evolution: reorganizations, standards changes and rootless peers

`crates/seikika-org/src/evolve.rs` plans and steps through a change to an organization scenario.
After every step, `seikika_org::evaluate` (validation, derivation, vocabulary composition) checks
five invariants: valid, rooted, governed, two-versions and accepted.

**Reorganizations.** Over all 206 moves of a non-root portal under another portal it may join, in
the 16 organizations (`SEIKIKA_EVOLUTION_ALL=1 cargo test -p seikika-org --test evolution`):
- Naive: two owners acting on their own orphaned the portal in all 206. 32 also left errors in
  the final state: `namespace.breaking` 15, `namespace.clash` 9, `term.alias` 6, `schema` 2.
- Protocol (joint, then commit): 180 finished with every invariant holding in every state. 26
  stopped before an invalid state, on `namespace.breaking` (21), `namespace.clash` (11) and
  `schema` (2) only.
- An error is identified by its code, place, term and the portals it is about. A first count
  left out the portals, so a conflict that the moved team extended to one more portal looked
  like the one already there: that count was 189 finished and 17 stopped.
  A conflict that loses a portal is the one already there, smaller, so a move that shrinks a
  conflict is never blocked by it (a review found that the stricter identity first blocked one).

Building the planner found three things:
- A mirror of the moved portal alone, without its subtree, left its own term alias dangling.
- Dropping a declaration whose holder no longer composes the team silently lost the term's
  meaning at the root, with no error. The planner now moves the declaration to the new parent,
  and a test checks the root still reads settlement's `Book` as the shared `Ledger`.
- A parent of components (monorepo `web`) is left with nothing when its only component moves.

**Standards.** On version-skew:
- Changing `ci.minutes` from integer to string breaks the company's view in place, and the
  rollout stops before the first adoption (`namespace.breaking`).
- Renaming the field by expand, then contract keeps every state valid.
- Dropping the field while a rule reads it stops on `cel.field`.
- Tightening the `fast` rule in place drops ledger's levels unaccepted; rolled out, each owner
  accepts their own.

**Peers.** `crates/seikika-org/src/peers.rs` runs gossip rounds over the 16 organizations with
their roots removed. Five properties hold:
- convergence to each link component;
- discovery without federation over a one-sided link;
- departure, which needed tombstones: without them a dropped member came back from a
  neighbour's older roster;
- partition and heal;
- unchanged validity under re-rooting, except a component aggregator composed from below.

**Browser.** In the browser, `seikika_simulate` (wasm, 6.4 MB) planned the deep-hierarchy move in
225 ms. The site build checks the 9 presets in `examples/enterprise-federation/changes.yaml`
against their stories, as the Rust test does. Two stories were wrong when first written, and
both checks caught them:
- the in-place type change was already invalid;
- search-ranking keeps links of its own when search leaves.

Playwright screenshots in light, dark and phone width found no console errors and no horizontal
overflow. Sources: Raft's joint consensus (confirmed through secondary sources), SWIM, Matrix
state resolution, RFC 7033 and Fowler's Parallel Change, read through search results.
[Decision](../decisions/D01M8Y6R88YM6RZX1SENZPMASMH.md)
