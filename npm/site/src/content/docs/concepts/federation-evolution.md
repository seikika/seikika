---
title: Changing a federation safely
description: How a reorganization, a new version of a standard, or adoption without a root portal can change a federation of portals without passing through an invalid state.
---

A federation of portals changes in many manifests at once, and each manifest has its own owner. When a team moves, the old parent's owner and the new parent's owner each make an edit. When a shared standard changes, every portal that includes it changes on its owner's schedule. Seikika treats each change as a short protocol with a few named steps. Seikika's validation and vocabulary checks evaluate every state in between, and the plan stops before any step that would add an error. A full-stack test confirms that these checks agree with `seikika validate --tree` on the catalog's organizations.

This page explains that model. It is for operators who run a portal in a federation and for authors of standards that other portals include. It assumes you know how portals compose, from [Federation across teams](/concepts/federation/).

The change engine and the peer model are prototypes. They are a library, `crates/seikika-org`, and no command uses them yet. See the [source for the prototype](https://github.com/seikika/seikika/tree/a1724d2e586906fd97d4e2a020723e80946e169a/crates/seikika-org/src). You can run them in the [evolution simulator](/federation/evolution/), which compiles them to WebAssembly. `federation.peers` is a proposal. The [last section](#what-you-can-use-today) lists what is built and what is planned.

## A worked example: moving a team up two levels

The example comes from the *deep hierarchy* organization in the [federation catalog](/federation/). Treasury's settlement team sits under payments, which sits under consumer, which sits under the company. The word *Ledger* means one thing across the company, and payments has declared that settlement's `Book` is a `Ledger`. Management decides that settlement now reports to the company directly.

### The usual way: two owners act on their own

1. Payments stops reading settlement. Settlement now reaches no root: the company can't see its results.
2. The company starts reading settlement. Settlement is back, but payments' declaration about `Book` stayed with payments, which no longer reads settlement. The company no longer reads `Book` as a `Ledger`. Payments' declaration now refers to a source that payments doesn't read, so payments, consumer and the company each report a `term.alias` error.

### As a protocol: joint, then commit

The same move takes two steps:

1. **Joint.** The company reads settlement beside payments. Every existing path to settlement still resolves, so nothing that was valid breaks. If the company's view had a vocabulary conflict with settlement, the plan would stop here, before anything live changed.
2. **Commit.** In one step, payments lets go. Every path to settlement is rewritten where its holder still reads settlement, and moved or dropped where it doesn't. Here, payments' declaration about `Book` moves to the company, so the company still reads `Book` as a `Ledger`.

Every state in both runs is evaluated by Seikika's validation, derivation and vocabulary checks. The usual way breaks two of the properties in the next section, `rooted` and `valid`. The protocol keeps all five.

## What counts as an invalid state

A state is an organization at one moment: every portal's manifest, the standards each one includes, and who reads whom. The engine checks five properties in every state, compared with the state before the change began.

| Property | Holds when |
|---|---|
| `valid` | The state has no error that the starting state didn't have. Every portal validates, and no parent's composed view has an error finding. |
| `rooted` | Every portal that reported to a root still reaches one. |
| `governed` | Every portal keeps some version of every standard it was held to. |
| `two-versions` | The change puts at most one more version of a standard in use than there was at the start. |
| `accepted` | Every drop in a level was accepted by the owner of the portal where it happened. |

A protocol is a plan whose every state keeps all five properties. If a step would break one, the plan stops before that step and reports the error. Nothing live has changed at that point, so the owners can decide what to do.

## Reorganizations: joint, then commit

The two steps come from the way the Raft consensus algorithm changes its own membership. Raft passes through a *joint* configuration, in which the old and the new members both take part, before it moves to the new one. In Seikika, the joint state is the new parent reading the team beside the old one. The commit is the one step that lets go.

The commit has to change every manifest that names the team's old place. Seikika addresses a source by its path, so that includes every portal that declared a term or a catalog alias for the team by path. In the example, the commit edits two manifests: payments' and the company's. The owners whose manifests a commit changes are the people who have to agree to it.

The engine tried every move of a portal under another portal it may join, across the sixteen organizations in the catalog: 206 moves. The test samples every fourth move by default, and `SEIKIKA_EVOLUTION_ALL=1 cargo test -p seikika-org --test evolution` runs all of them.

| Way | Result |
|---|---|
| Usual (two owners on their own) | All 206 left the team without a root between the two edits. 32 also left errors at the end: conflicts in the new parent's vocabulary, a path that named the old place, or a parent left with no components. |
| Protocol (joint, then commit) | 180 finished with all five properties holding in every state. 26 stopped before an invalid state. |

The moves that stopped are decisions only people can make. In each, the new parent's view would have a vocabulary conflict (`namespace.clash` or `namespace.breaking`), or the move would leave a parent of components with nothing in it (`schema`). A path never stopped a move, because the commit rewrites paths.

## Standards: expand, migrate, contract

No owner can update every portal that includes a standard at the same moment. A change to a shared standard is a rollout whether or not anyone plans it. So the protocol for a standard is the one software teams use to change an interface without breaking its users at once: publish the new version beside the old one (expand), let each portal adopt it (migrate), and retire the old version when nobody uses it (contract).

Seikika's vocabulary checks already determine which rollouts are safe. When two versions of one standard are in use under a parent, a field whose type changed between them is an error (`namespace.breaking`), and a field that one version has and the other lacks is information (`namespace.skew`). The engine's tests cover three cases in the version-skew organization, and the simulator shows the first two:

| Change | Result |
|---|---|
| Change the type of `ci.minutes` from integer to string | Edited in place, the company's view breaks at once, because two portals run `ci@2`, where `minutes` is still an integer. As a rollout, the plan stops before the first adoption. A changed type must become a new field first. |
| Rename `minutes` to `durationMinutes` | As expand, then contract, every state validates. Portals that haven't adopted yet show as skew, which is not an error. |
| Remove `minutes` while a rule still reads it | The plan stops on `cel.field`. The rule has to move before the field goes. |

### When nothing breaks but levels fall

Some changes are valid everywhere and still cost teams their levels, such as a rule whose threshold tightens. A change to a meta-standard often works this way. Edited in place, every adopter's level falls in the same step, and no owner agreed to it. Each portal's [ratchet](/concepts/scorecards/) then reports a regression at once.

As a rollout, each owner adopts the stricter version on their own schedule and accepts their own drop when they do. That is what the `accepted` property checks. In the simulator, the *Tighten a rule* example shows both runs.

## Federation without a root

The examples above assume a top portal that composes everyone. Many teams adopt Seikika before anyone above them does, and there is no top for them to join. The proposed answer is peers.

- **Each portal names the peers it reads**, as it names report sources today, with the same tokens, audiences and freshness rules.
- **Each publication carries a roster**: the portals it has heard of, and the newest heartbeat it has seen for each. Portals learn about each other from the reports they already read, so finding each other costs no new requests. This is gossip, as in the SWIM membership protocol.
- **Finding a portal is one-sided. Federating with it takes links from both sides.** A portal learned from a roster is only a candidate. A portal composes another only along a chain of links that both sides made, so nobody is pulled into a view they didn't agree to.
- **Every portal composes its own view.** There is no global answer to wait for. Two portals that federate with the same members compose the same members.
- **A portal that goes quiet is suspected, then dropped.** A dropped portal keeps a tombstone, so an older roster can't bring it back.
- **A root that arrives later is one more peer.** When a CTO's office adopts Seikika, its portal links both ways with the divisions, and nothing about the divisions changes.

The peer prototype has five property tests, run with the roots removed. Two run over all sixteen organizations. Every portal learns exactly the portals joined to it by a chain of mutual links. A portal's own view validates as it did under its root, with one exception: a parent that only groups components can't be composed from below by one of them. The other three each run on one organization. They check that a one-sided link lets a portal discover another without federating with it, that a portal that leaves stays gone, and that a network split divides the views along the cut until the network heals and the views merge again.

## Explore it in the simulator

The [evolution simulator](/federation/evolution/) plays each change both ways, side by side, one state at a time. Its data comes from the federation catalog's fixture organizations, and the engine runs in your browser, so nothing reads live portals.

- **Reorganize.** Pick *Move a team up two levels* for the example on this page. Each run shows the organization as a tree, and lists the five properties under it with ✓ or ✗ for the current state. In the joint state the team appears twice, and its copy under the new parent has a dashed outline. An orphan has a dashed red outline and ⌀, and a portal with a new error has a red outline and ✗. *A reorg that needs a decision first* shows a plan that stops, with the error that stopped it. Under the runs, *Try your own move* runs any move in any of the sixteen organizations.
- **Change a standard.** Compare *Change a published field's type* with *Rename a field by expand, then contract*. *Tighten a rule* lists the levels that fell in each state and whether their owner accepted them.
- **Peers without a root.** Pick a portal to see whom it knows, whom it federates with, and whom it suspects. The number in each portal is how many portals it has heard of. Its own composed view is evaluated after the last round, so the panel shows it only when the scrubber reaches the end.

## What you can use today

| Capability | Status |
|---|---|
| The evolution simulator | On this site |
| The change engine and peer model | A prototype library in `crates/seikika-org` (`evolve.rs`, `peers.rs`), tested over the sixteen organizations. No command uses it yet. |
| `namespace.breaking`, `namespace.skew` and `cel.field` checks | In `seikika validate --tree` |
| A command that plans a change across portals and lists the owners each step needs | Planned |
| Addressing a source by its portal's key, so a move touches only the two parents | Planned |
| `federation.peers` and rosters on publications | Planned |
| Two versions of a standard served together, with a regression accepted by the portal that adopts | Planned |
| A preview of whose levels fall before a standard is published | Planned |

## See also

- [Change without a coordinator](/philosophy/change-without-a-coordinator/): why Seikika borrows these protocols from distributed systems, and what it leaves out.
- [Federation across teams](/concepts/federation/): kind extensions, namespaces and declared terms.
- [Standards and meta-standards](/concepts/standards-and-meta-standards/): what a meta-standard scores.
- [Federation evolution design](https://github.com/seikika/seikika/blob/main/docs/design/federation-evolution.md): the measurements, the options considered and the proposals.
