---
title: Change without a coordinator
description: Why Seikika borrows change protocols from distributed systems such as Raft and SWIM, what it leaves out, and what that means for reorganizations and changes to standards.
---

An organization that runs Seikika is a distributed system. Each team's portal runs on its own schedule, and its owner decides when to merge a change. Nobody can edit every manifest at once, and nobody should have to. So Seikika treats a reorganization or a change to a standard the way distributed systems treat a change to their own membership: as a protocol whose every intermediate state is safe, and in which the people a change affects agree to their part of it.

This page explains that choice. [Changing a federation safely](/concepts/federation-evolution/) shows how it works, and the [evolution simulator](/federation/evolution/) plays it one state at a time.

## Why Seikika needs no consensus

Consensus algorithms such as Paxos and Raft let a group of servers agree on one value, even when some of them fail. Seikika never needs that, because no two portals ever write the same value. A portal is the only author of its own manifest and its own results. A parent composes what its children publish, and its view is its own. The Matrix protocol makes a similar choice for chat rooms: each server works out the room's state from the same events by the same rules, without a central authority, so servers that have seen the same events agree. [Raft paper, Ongaro and Ousterhout, 2014](https://raft.github.io/raft.pdf) · [Matrix state resolution](https://spec.matrix.org/v1.2/rooms/v2/)

What portals do share is configuration: who reads whom, which standards each one includes, and which words they agree mean the same thing. A reorganization rewrites the first. A new version of a standard rewrites the second, and often the third. That configuration is where the distributed systems literature has the most to offer, because changing a running system's configuration without a bad moment is a problem those systems had to solve.

## What Seikika borrows

| Idea | Where it comes from | What Seikika does with it |
|---|---|---|
| A joint state before a commit | Raft changes its membership through a joint configuration, in which agreement needs a majority of the old members and a majority of the new, so the old and new configurations can never decide independently. | A team that moves is read by both parents during the move. Then one commit lets go and rewrites every path to the team. |
| Check before you commit | A Paxos proposer first asks the acceptors what they have already accepted, then proposes only a value consistent with their answers. | A plan checks each step's resulting state with the real pipeline and stops before one that adds an error. |
| Gossip, then suspicion | SWIM piggybacks membership updates on its failure detector's probe messages, and suspects a silent member before declaring it failed. | Rosters ride on the reports portals already read. A quiet portal is suspected, then dropped, and a tombstone keeps it dropped. |
| Expand, migrate, contract | Parallel change lets an interface change while everything that uses it keeps working. | A new version of a standard is published beside the old one, adopted portal by portal, then the old one is retired. |
| Evolve a schema so old and new readers both work | Schema evolution rules, such as Protocol Buffers' rules for updating a message type | A field whose type differs between two versions in use is an error. A missing field is only information. |

Sources: [Raft paper](https://raft.github.io/raft.pdf) (section 6, cluster membership changes) · [Paxos Made Simple, Lamport, 2001](https://lamport.azurewebsites.net/pubs/paxos-simple.pdf) · [SWIM, Das, Gupta and Motivala, 2002](https://courses.grainger.illinois.edu/cs425/fa2022/dsn02-SWIM.pdf) · [Parallel Change](https://martinfowler.com/bliki/ParallelChange.html) · [Protocol Buffers: updating a message type](https://protobuf.dev/programming-guides/proto3/#updating)

Seikika leaves out the parts that exist to agree on a value: leaders, replicated logs, terms and ballots. It also leaves out probing. A parent's ordinary refresh already shows whether a child is publishing.

## Who has to agree

In Raft, a membership change needs a majority of the old members and a majority of the new. In Seikika, a change needs the owners of the manifests it edits, and nobody else. That makes the quorum concrete. Moving a team needs its old parent and its new parent. A standard's author can publish a new version, but each owner decides when their portal adopts it.

The size of that group is a design fact worth watching. Today a portal names a source by its path, so a move also needs every portal that declared a term or an alias for the team by its old path. In the catalog's deep hierarchy, moving settlement under the company edits payments and the company. A declaration further up would add its owner too. Addressing a source by the portal's key instead of its path would bring every move back to its two parents.

## The same shapes in the organization

These protocols were written for servers. Their shapes also describe how people change an organization well. The table is an analogy that guides Seikika's design. It is not a study of how organizations change.

| In the protocol | In the organization |
|---|---|
| A joint state | A short, explicit period of dual reporting: the team answers to both parents, and both see its results |
| The commit | The announcement: one change that every affected owner signs at the same time |
| Stop before an invalid state | Raise each conflict before the move starts |
| Expand, migrate, contract | A deprecation window with an end date, run as a campaign |
| A drop accepted where it happens | Consent: whoever's level falls agrees to it when they adopt, instead of a central team lowering everyone's level at once |
| At most one extra version in use | A limit on how many changes are in flight at once |

The consent row matters most for standards. A standard that tightens is valid everywhere, so nothing breaks, yet every team that adopted it can lose a level in one step. If the author edits it in place, the cost lands on every team at once and nobody agreed to it. If the author publishes a new version, each team pays its own cost when it chooses to adopt. The second way also tells the author which teams have moved, which is the evidence they need before retiring the old version. Teams that think the new rule is wrong should have a way to say so, as [Why teams need room to dissent](/philosophy/dissent/) describes.

## Adoption without a top

Most of Seikika's federation designs assume a top portal that composes everyone. Real adoption often starts in the middle: one division, or two teams that work together, before any executive buys in. A design that requires a root would leave those teams nothing to join.

Peer federation removes the requirement. Each portal links to the peers it chooses and composes its own view. Finding a peer is one-sided, but federating takes links from both sides, so no team is pulled into a view it didn't agree to. When a CTO's office adopts later, its portal links to the divisions like any other peer. The hierarchy is one shape the peers can take, and peers can federate before it exists. Peer federation is a proposal with a prototype. Two of its properties are tested over all sixteen organizations in the [federation catalog](/federation/), and three on one organization each.

## Show it, then measure it

Diego Ongaro's RaftScope animates a Raft cluster, so you can watch elections and log replication happen one message at a time. Seikika's evolution simulator applies the same idea to changes in an organization. It plays the usual way and the protocol side by side, one state at a time, and Seikika itself checks every state. [RaftScope](https://github.com/ongardie/raftscope) · [The Secret Lives of Data](https://thesecretlivesofdata.com/raft/)

The visualization only illustrates a claim. The evidence is the measurement behind it. Across 206 possible moves in the sixteen catalog organizations, the usual way left the team without a root in every case, and the protocol finished 180 moves with every check holding and stopped the other 26 before an invalid state. Those organizations are fixtures written for testing. The numbers describe how the model behaves on them, and they do not yet measure how real teams change. [Federation evolution design](https://github.com/seikika/seikika/blob/main/docs/design/federation-evolution.md)

## What a standard's author can do now

The planning command and two-version rollouts are not built yet. You can follow the same steps by hand:

1. Before you publish, find out who the change costs. Run `seikika test` on the package's test portal. Then, in a checkout of an adopting portal, point its `include` at your local copy of the new version and run `seikika report <portal> --baseline <results-file>`. The ratchet prints a `✗ worse` line for each entity whose level falls and exits 1. Don't commit that change. It only measures the cost.
2. Make a breaking change additive first. Add the new field beside the old one, move the rules that read it, and remove the old field in a later version.
3. Publish a new version instead of editing the old one in place, when the teams that include it have different owners.
4. Let each owner adopt on their own schedule and accept their own drop by recording it in their own baseline. The command `seikika report <portal> --baseline <results-file> --update --accept <scorecard>` writes the new results and lists the accepted regressions instead of failing. It also restarts any campaign over that scorecard, because the standard changed. Add `--keep-campaigns` to keep a campaign's recorded start.
5. Retire the old version when nobody includes it.
