# Federation Evolution: No Root, and Change as a Protocol

*Status: proposed, with prototypes (D01M8Y6R88YM6RZX1SENZPMASMH). This document is about the box:
how portals find each other, and how an organization of portals changes without passing through
an invalid state. It adds no tool. The prototypes are `crates/seikika-org/src/evolve.rs`,
`crates/seikika-org/src/peers.rs`, and the
[evolution simulator](../../npm/site/src/pages/federation/evolution.astro) in the docs.*

## 1. Conclusion

Seikika is a distributed system, but not one that needs consensus. A portal is the only writer of
its own data, so no two portals ever have to agree on one value. Matrix makes the same choice:
convergence instead of consensus. What portals do have to agree on is their **configuration**:
- who reads whom;
- which standards each one runs;
- which words they share.

That configuration is exactly what reorganizations and standards changes rewrite. Consensus
systems have hard-won answers for changing configuration, and two of them carry over:

| Question | Answer | Evidence |
|---|---|---|
| Can portals federate without a top-level authority? | Yes. Portals link as peers. Each publishes a roster of the members it has heard of, and every portal composes its *own* view. Finding a portal is one-sided; federating with it takes links from both sides. A portal that goes quiet is suspected, then dropped, as in SWIM. | `peers.rs`, 5 property tests over the 16 organizations: convergence within the link graph's diameter, consent, departure, partition and heal, and views that agree (§3) |
| What breaks when management reorganizes? | Done the usual way, by two owners on their own, every one of 206 possible moves in the 16 organizations broke the federation: the moved portal was orphaned between the two edits. 32 also left errors, through paths that named the old place and conflicts in the new parent's vocabulary. | `evolve.rs` with the real pipeline; `tests/evolution.rs` (§4.2) |
| How does a reorganization stay valid? | As Raft changes membership. First a **joint** state, in which the new parent reads the team beside the old one (C_old,new). Then one **commit** that lets go and moves every path and declaration with the team. Each step is checked before it runs. | 180 of 206 moves finished with all five invariants holding in every state. 26 stopped before an invalid state, each on a decision only people can make (§4.2) |
| How do standards evolve without an invalid state? | No one can update every adopter at once, so a standard changes as a rollout: publish the new version beside the old, let each portal adopt it, retire the old one (expand, migrate, contract). Seikika's vocabulary check already has Protobuf-style compatibility rules: a changed field type is an error while both versions are in use, and a missing field is only skew. So a breaking change has to become an additive one first. | Presets `change-a-field-type` (stops at the first adopter), `rename-a-field` (every state valid) (§4.3) |
| What about meta-standards, where nothing becomes invalid but levels fall? | Edited in place, every adopter's levels fall in one step and nobody accepted it: the ratchet goes red everywhere. Rolled out, each owner accepts their own drop when they adopt. | Preset `tighten-a-rule` (§4.4) |

The simulator shows these as RaftScope shows Raft: one state at a time, the naive way beside the
protocol, with Seikika checking every state in the browser. §6 lists what to build next.

## 2. What the consensus literature gives Seikika

| Source | What it does | What Seikika takes | What it doesn't |
|---|---|---|---|
| Raft's joint consensus (Ongaro and Ousterhout) | A membership change passes through C_old,new, where decisions need majorities of both, so two disjoint majorities can never form | A reorganization passes through a joint state where both parents read the team. A commit then moves everything at once. The owners whose manifests the commit touches play the part of the quorum. | Leaders, logs and terms: portals agree on no shared value |
| Paxos | Agreement on one value despite failures | Nothing directly. A ballot's "propose, then commit only if nothing conflicts" is the shape of a gated plan. | Agreement among acceptors: each portal is the only author of its own manifest |
| SWIM (Das, Gupta and Motivala) | Membership by gossip piggybacked on probes, suspicion before declaring failure | Rosters carried on publications that parents already poll; suspect a member after a few quiet rounds, drop it later, keep a tombstone | Probing: a parent's ordinary refresh already shows liveness |
| Matrix state resolution | Servers converge on room state without a central authority by a deterministic rule | Every portal computes its own view by the same rules, so portals that see the same members agree | Conflict resolution of shared state: Seikika has none to resolve |
| WebFinger (RFC 7033) | Discovery through a well-known path, verified by a link back | A peer link names a URL or git source, and federation is confirmed by the link back | Identity for people: a portal's identity is where it is read from |
| Parallel change (Fowler; Kerievsky) | Expand, migrate, contract an interface so it works at every step | Standards change as rollouts with two versions served together; readers move before a field goes | Deployment mechanics |
| Protobuf and schema-evolution practice | Never change a published field's type; add a new field | Already in Seikika: `namespace.breaking` is an error and `namespace.skew` is information (`vocabulary.rs`) | — |

The people side follows the same shapes. These are analogies, not measurements:

| Protocol idea | In an organization |
|---|---|
| Joint state | A short, explicit period of dual reporting: the team answers to both parents, and both see its results |
| Commit | The announcement: one change that every affected owner signs, not a trickle of edits |
| Stop before an invalid state | Escalate a conflict before the move, not after people discover it |
| Expand, migrate, contract | A deprecation window with an end date: a campaign |
| Accepted by the owner where it happens | Consent: whoever's level falls agrees to it as they adopt, rather than a central team breaking everyone at once |
| At most one extra version in use | Limit how many changes are in flight at once |

## 3. Federation without a root

### 3.1 The problem

Today a parent names its children: `federation.reportSources`, `federation.children`, or an org
portal over a forge. To see a whole organization, someone has to own the top. Teams that adopt
Seikika before their CTO does have no top to join.

### 3.2 Options

| Option | How it works | Verdict |
|---|---|---|
| A root portal (today) | One portal lists or discovers everyone | Keep it for organizations that have one; it can't be a requirement |
| A registry repository | A shared repo lists every portal; each reads it | A soft root: someone owns the list. Fine as a seed, not as the model |
| Forge discovery | Scan an organization's repositories for `.seikika/` | Already built for GitHub org portals; needs an org-wide token, so it is a root by another name |
| **Peers with gossip** (proposed) | Each portal links to the peers it chooses, publishes a roster, and composes its own view | Proposed: no owner, no new service, and the hierarchy is a special case of it |
| A DHT (Kademlia and similar) | Structured routing to find any member | Rejected: organizations have tens to thousands of portals, not millions; a DHT's routing and churn handling cost more than they save |
| Consensus (Raft, Paxos) | Agree on a membership list | Rejected: nothing needs one agreed list; each portal's own view is the answer |

### 3.3 The design

- **`federation.peers`** names the portals a portal reads, by `url` or `git`, like a report
  source, with the same token, audience, refresh and staleness rules.
- **A roster on the publication.** Each publication adds a `peers` block: every member the portal
  has heard of, each member's own links, and the newest heartbeat seen for it. The heartbeat is
  the member's input version or `asOf`, which is already there. Parents already poll publications
  cheaply (a 304 when nothing changed), so gossip costs no new requests.
- **Discovery is one-sided; federation is mutual.** A member learned from a roster is a candidate.
  A portal composes another only along a chain of links made from both sides. Nobody is pulled
  into a view they didn't agree to, and the child's ceiling and the parent's audience rules apply
  on each edge as today.
- **Every portal is the root of its own view.** There is no global answer. Portals that federate
  the same members compose the same members.
- **Failure detection reuses freshness.** A member whose heartbeat hasn't risen for `maxStaleness`
  is suspect; later it is dropped, with a tombstone so an older report doesn't resurrect it.
- **Words are agreed in pairs.** Without a parent where catalogs meet, `federation.terms` becomes
  a bilateral agreement: a word is shared between two peers when both declare it.
- **A CTO who buys in later is one more peer.** When the CTO adopts, their portal links both ways
  with the divisions. Nothing about the divisions changes.

### 3.4 What the prototype shows

`peers.rs` runs synchronous gossip rounds over the 16 organizations, seeded with mutual links
between each portal and its parent, and between portals whose teams interact. It leaves out the
roots to model adoption without a top. `tests/peers.rs` holds five properties:

| Property | Result |
|---|---|
| Without its root, every portal learns exactly its link component, within as many rounds as there are portals | Holds in all 16 |
| A one-sided link discovers but doesn't federate; links from both sides join two components | Holds (divisional) |
| A portal that leaves is dropped everywhere and stays dropped | Holds (team-topologies), thanks to tombstones; without them a dropped member came back from a neighbour's older roster |
| A partition splits the views along the cut; healing reconverges them | Holds (deep-hierarchy) |
| Re-rooting doesn't change whether a portal validates, evaluated by the real pipeline | Holds, with one exception. A portal that aggregates components (monorepo `web`) can't be composed from below by one of its own components, and with nothing of its own it fails. Peering composes results, not structure. |

The peer view of two divisions that federate without a group surfaces `term.collision` on
Account, Plan and Service: the words those peers have to agree on between themselves.

## 4. Change as a protocol

### 4.1 What "invalid" means

Every state is evaluated by the real pipeline (`seikika_org::evaluate`: validation, derivation,
vocabulary composition) and checked for five invariants:

| Invariant | Holds when |
|---|---|
| `valid` | No error the starting state didn't have: every portal validates, and no composed view has an error finding |
| `rooted` | Every portal that reported to a root still reaches one |
| `governed` | Every portal keeps some version of every standard it was held to |
| `two-versions` | A change puts at most one more version of a standard in use than there was at the start |
| `accepted` | Every drop in a level was accepted by the owner of the portal where it happened |

### 4.2 Reorganizations

Moving every non-root portal under every other portal it may join gives 206 moves across the 16
organizations.

**The naive way** is what happens when two owners act on their own. The old parent stops reading
the team, then the new one starts.

| Outcome | Moves | Cause |
|---|---|---|
| Orphaned between the two edits (`rooted`) | 206 of 206 | Two edits by two owners, in some order |
| Errors in the final state (`valid`) | 32 of 206 | `term.alias` (6): a term declared by path names a place the team left. `namespace.clash` (9) and `namespace.breaking` (15) in the new parent: conflicts that already existed and now meet, or that the team's arrival extends to one more portal. `schema` (2): a parent of components left with none |

**As a protocol:**
1. **Joint.** The new parent reads the team (its whole subtree) beside the old one. Every path to
   the team still resolves. If the new parent's view has a conflict, the plan stops here and
   nothing live has changed.
2. **Commit.** In one step, the old parent lets go. Every path that named the team is rewritten
   where its holder still composes the team. A declaration whose holder no longer does moves to
   the new parent, so the term keeps its meaning above.

| Outcome | Moves |
|---|---|
| Finished, all five invariants holding in every state | 180 |
| Stopped before an invalid state | 26: `namespace.breaking` (21), `namespace.clash` (11) and `schema` (2) only, never a path |

**The finding behind the commit.** A commit can rewrite paths only because it is atomic across
every manifest it touches: the old and new parents, and every portal that declared a term or a
catalog alias for the team by path. Moving settlement under the company in deep-hierarchy edits
two manifests, payments' and the company's, because only payments declares by path; a declaration
further up would add its owner. Raft needs a quorum of the old and new configurations; Seikika's
path references make the quorum everyone on the path who names the team. Addressing a source by its portal's key instead of its path would shrink every commit to
the two parents (§6, P2).

Where an ancestor no longer composes the team after the move, the commit treats its references in
two ways. A term declaration moves to the new parent, so the term keeps its meaning above. A
catalog alias is dropped, because it only renamed the team's entities for that ancestor's
catalog.

A test checks that meaning survives the move. Before, the company read settlement's `Book` as
the shared `Ledger` through `consumer/payments/settlement`. After the planned move it reads it
through `settlement`. The naive move lost it, and payments' declaration was left naming a source
it no longer reads: `term.alias` errors at payments, consumer and the company.

### 4.3 Standards

For independently published reports, a shared package can now declare its current version and
compare its resolved definitions with a team's version. The [GitLab adoption replay](../../examples/gitlab-federal-adoption/README.md)
shows the version warning and the return of the peer comparison after the team upgrades.

There is no global "now" across portals whose owners merge on their own schedules. So a change to
a shared package is a rollout, whether anyone plans it or not:

| Change | Edited in place | Rolled out as a protocol |
|---|---|---|
| Change `ci.minutes` from integer to string | The company's view breaks at once (`namespace.breaking`): search and storefront still run `ci@2`, with integers | Stops before the first adoption, which would put two types of one field under the company |
| Rename `minutes` to `durationMinutes` as expand (add the field, fill both, move the rule), then contract (drop `minutes`) | — | Every state valid. Portals that haven't adopted yet show as `namespace.skew`, which is information, not an error |
| Drop `minutes` while the `fast` rule still reads it | — | Stops: `cel.field`. Readers move before a field goes |

The engine already had the rules a rollout needs. The protocol makes them the gate for each step.

### 4.4 Meta-standards and falling levels

A change to a rule's threshold is valid everywhere and still costs people levels. The engine
compares every entity's level between states:

- **In place:** both of ledger's portals regress in one step (silver to bronze on `ci-baseline`),
  and no owner accepted it. This is the red ratchet everywhere at once that changing Seikika's own
  meta-standards produces today, where `report --accept` then accepts everything for everyone.
- **Rolled out:** each portal's owner adopts the new version and accepts their own drop at that
  moment. `accepted` holds in every state, and the old version is retired once nobody uses it.

What this asks of the product is in §6 (P4, P5).

## 5. The simulator

The simulator reuses the playground's engine rather than modelling Seikika: `seikika-org`
compiled to WebAssembly, with one new entry point, `seikika_simulate`.

| Part | What it is |
|---|---|
| State | An organization scenario (`scenario.rs`) |
| Step | A group of edits made together (`evolve::Edit`): set or drop a parent, mirror a subtree under a second parent, rewrite or move a path declaration, publish, adopt or retire a package version |
| Plan | The steps for a change, made naively or as a protocol; a planned change is checked before each step and stops before one that adds an error |
| Trace | Every state evaluated by the real pipeline, with its new errors, falling levels and the five invariants |
| Peers | Synchronous gossip rounds with links, departures and partitions; at the end, each portal's view evaluated |
| Presets | `examples/enterprise-federation/changes.yaml`: six changes and three peer networks, each with the outcome its story claims. `tests/evolution.rs` and the site build both check it, so a story can't drift from the engine |

The page takes RaftScope's lessons:
- It shows one state at a time, with a play button and a scrubber.
- It puts the naive way and the protocol side by side.
- A portal glides to its new place when it moves.
- A joint state is dashed, an orphan or an error is red, and each invariant is a chip that turns
  red in the state that breaks it.
- "Try your own move" runs any reorganization of any of the 16 organizations in the browser.

**Limits of the model:**

| Limit | Effect |
|---|---|
| A scenario portal has one parent | The joint state copies the subtree under the new parent. Paths inside the copy are renamed to the copy's keys, since a real portal read by two parents keeps one set of paths. |
| Rounds are synchronous | Gossip delays are counted in rounds, not seconds |
| A peer view drops path declarations | Terms declared for the hierarchy don't carry over; a peer view shows what peers would have to agree on |
| Levels are compared per entity and scorecard | A level that rises elsewhere doesn't offset one that falls |

## 6. Proposals

| # | Proposal | Fixes | Evidence |
|---|---|---|---|
| P1 | `seikika plan --tree` for a change across portals: it takes a reorganization or a package change, prints the protocol's steps, the owners each step needs, and where it would stop | Changes made blind across many manifests | The planner exists (`evolve::plan`); the CLI would run it over checkouts, as `validate --tree` does |
| P2 | Address `catalogAliases` and term aliases by portal key, resolved wherever the portal sits, as well as by path | A move's commit touching every ancestor; meaning silently lost | 6 of 32 moves that added errors added a path reference error; a commit edits every manifest that names the team by path |
| P3 | `federation.peers`, a roster on publications, mutual-link federation, suspicion from freshness | Adoption without a root | `peers.rs` and its five properties |
| P4 | Serve two versions of a standard in a portal tree, and accept a ratchet regression by adoption (`report --accept` scoped to the version a portal adopted, recorded in the campaign) | The red-everywhere ratchet after a meta-standard change | Preset `tighten-a-rule` |
| P5 | An impact preview before publishing a standard: the entities whose levels fall, by owner, from the fixtures and the last results | Discovering a meta-standard's cost after merging it | `evolve::regressions` computes it today |
| P6 | Pairwise term agreements between peers | Vocabulary without a parent where catalogs meet | Peer views surface `term.collision` between peers |
| P7 | A served parent that reads a child at two places during a joint state, and says so on the source | A real joint state, not a simulated one | The joint state never added an error in the 180 moves that finished |

## Sources

- D. Ongaro and J. Ousterhout, "In Search of an Understandable Consensus Algorithm" (Raft;
  membership changes and joint consensus). The mechanism was confirmed through secondary sources
  (Educative, OpenRaft's documentation, the raft-dev list); the paper was not fetched.
  https://raft.github.io/raft.pdf.
- RaftScope, D. Ongaro's visualization, and "The Secret Lives of Data", which inspired it:
  https://github.com/ongardie/raftscope, https://raft.github.io/.
- A. Das, I. Gupta and A. Motivala, "SWIM: Scalable Weakly-consistent Infection-style Process Group
  Membership Protocol", DSN 2002.
  https://courses.grainger.illinois.edu/cs425/fa2022/dsn02-SWIM.pdf.
- Matrix state resolution v2 and v2.1, and Kegan Dougal's "convergence over consensus" slides:
  https://spec.matrix.org/v1.2/rooms/v2/,
  https://matrix.org/blog/2025/08/project-hydra-improving-state-res/,
  https://matrix-2025.pages.dev/slides/slides_YK9F38.pdf.
- RFC 7033, WebFinger, and the W3C SocialCG report on ActivityPub and WebFinger:
  https://www.rfc-editor.org/rfc/rfc7033, https://w3c.github.io/cg-reports/socialcg/CG-FINAL-apwf-20240608/.
- M. Fowler, "Parallel Change": https://martinfowler.com/bliki/ParallelChange.html.
- Seikika: `crates/seikika-model/src/vocabulary.rs` (`check_versions`: `namespace.breaking`,
  `namespace.skew`); `crates/seikika-org/src/evolve.rs`, `peers.rs`; `tests/evolution.rs`,
  `tests/peers.rs`; [enterprise federation](./enterprise-federation.md);
  [federated storage](./federated-storage.md); [federated actions](./federated-actions.md);
  and the [federation threat model](./federation-threat-model.md), whose child-to-parent rules apply to
  every peer edge: a roster is a child's input, bounded, and never a reason to link.
