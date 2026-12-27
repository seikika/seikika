---
id: D01M8Y6R88YM6RZX1SENZPMASMH
decided: 2026-12-03T22:00:00Z
---

# Organizations change by protocol, and federate without a root

## Decision Outcome

Seikika needs no consensus: a portal is the only writer of its own data. It needs safe changes to
configuration: who reads whom, which standards each portal runs, and which words portals share.
These rules borrow the answers from consensus systems.

1. **A reorganization is joint, then commit.** The new parent reads the team beside the old one
   (Raft's C_old,new). Then one commit lets go and moves every path and declaration that named
   the team. Each step is checked by the real pipeline before it runs, and a plan stops, rather
   than enter a state with a new error. In the 16 organizations, 180 of 206 moves finished with
   every invariant holding in every state; 26 stopped, each on a vocabulary conflict or an
   emptied parent. Two owners acting on their own orphaned the team in all 206, and broke the
   federation outright in 32.
2. **A standard changes as a rollout.** No one updates every adopter at once, so a new version
   is published beside the old, adopted portal by portal, and the old one retired (expand,
   migrate, contract). A breaking change (a published field's type) is stopped before the first
   adoption; it becomes an additive change first, and readers move before a field goes.
3. **A level that falls is accepted where it falls.** A stricter rule, a meta-standard included,
   is rolled out so that each owner accepts their own drop when they adopt it, instead of every
   ratchet going red at once.
4. **Federation needs no root.** Portals link as peers, carry a roster on their publications,
   and each composes its own view. Discovery is one-sided; federating takes links from both
   sides. A quiet portal is suspected, then dropped, with a tombstone. A root that joins later is
   one more peer.
5. **Every state is checked for five invariants:** valid, rooted, governed, two-versions and
   accepted.

## Confirmation

The prototypes (`seikika_org::evolve`, `seikika_org::peers`) and the evolution simulator in the
docs exist. The product changes are proposals, ranked in the design §6: `plan --tree` for
changes, key-addressed sources, `federation.peers`, two versions served together with acceptance
by adoption, an impact preview for standards, and pairwise terms.

## More Information

See [federation evolution](../design/federation-evolution.md). Extends
[enterprise federation](./D01M8W1HS7H5R80QYAAWY2MXASE.md) and
[federated storage](./D01M8WVY9E7G9NKSNS232FAKY7T.md).
