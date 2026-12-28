---
id: D01MATQNM6BB5112H80MJMNYSZW
decided: 2026-12-27T04:36:27Z
---

# Measure the core from the server, and plug capabilities into it

## Context and Problem Statement

The owner asked how the core stays small while the Backstage capabilities build on it, and chose this answer on
2026-12-27, for after 0.20.0. It serves maintainers and is about the box. It replaces one answer of
[the explainers' decision](D01MARC6N546GGPQ37NTQ4F9GHB.md): what the core is.

The core was measured as every crate that `seikika-cli` links. The command line's tooling therefore counted as
core, and nothing stopped the server from calling it. The server crate also named documents, tool panels and workloads in its
routes, its snapshot and its MCP tools, so each new capability changed the core.

## Considered Options

| Option | Why it lost or won |
|---|---|
| The server in `seikika-serve`, capabilities in `seikika-capabilities` | Chosen. Cargo refuses a call in the wrong direction |
| Modules with a check of their own | The coupling check would have to know what Cargo already does, and the command line's dependencies would still be the server's |
| Each capability as its own process | It would send every caller's permissions over the wire, or trust another process with them |
| A crate for the command line's standards tooling | It moves lines to a place that nothing needs |
| Secret stores as connectors | Circular: a connector's own token comes from one |

## Decision Outcome

The core is the crates that `seikika-serve` links, except `seikika-capabilities`. It is computed from Cargo.

A capability implements the `Capability` trait of `seikika-api` in `seikika-capabilities`, and `seikika-serve` is the one place
that lists them. When a snapshot is published, each capability projects its part of it. The parts are replaced together
with the snapshot, so a page and its documents never disagree about who may read them.

These are two new crates because [a crate needs an independent dependency or compilation boundary](D01MA792GR2F8M6AVHR8VWVGR9D.md),
and that boundary is the point: the server must build without either the command line or a capability.

## Consequences

- A capability that the trait can carry needs no change to the server crate.
- What a portal answers, and how fast, did not change. The program is larger, because generic code is compiled into more crates.
- Two more crates are published with each release.
- Sign-in, notifications and the readers of GitHub and GitLab checks are still in the core.
- The trait serves this repository only and promises nothing to code outside it.

## Confirmation

`npm/site/scripts/architecture-data.mjs` fails when a crate of the core depends on a capability, a connector, a surface or
the command line. [The research log](../research-log/2026-12-27-the-core-before-and-after-two-moves.md) has the comparison of both builds.

Reopen this when a capability needs something that the trait does not offer, or an operator wants to run the server without one.
