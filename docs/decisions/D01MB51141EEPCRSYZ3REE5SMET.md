---
id: D01MB51141EEPCRSYZ3REE5SMET
decided: 2026-12-31T03:07:10Z
---

# A restarted server takes connector control from the one before it

## Context and Problem Statement

This is operator work, top-down, about the box. It was decided in a coding session and awaits the owner's review in the
pull request.

With Postgres, one instance runs the connectors and holds a lease of ten seconds for that. `serve --detach` keeps a
second process that starts a crashed server again. The new server then waited until the dead one's lease had expired,
about eight seconds without connectors, and said nothing about it.

## Considered Options

- Log that the server waits. The gap stays.
- Shorten the lease. A busy instance would lose control for no reason.
- Release the lease of a server that is known to be dead.

## Decision Outcome

The last one, only where it is known. The keeper gives its servers an ID that no other keeper has, in
`SEIKIKA_KEEPER`, and the name of each lease holder contains it. A keeper starts a server only after the one before
has ended. A server that finds a lease of its own keeper releases that term and takes control.

Two instances on one host without a keeper, or with two keepers, still wait for the lease: the other one may run.

## Consequences

Connectors are back about two seconds after a crash. The release names the term it saw, so it cannot end a newer one.
Whoever sets `SEIKIKA_KEEPER` to one value for two running instances makes them take control from each other.

## Confirmation

A unit test covers which names count as an earlier server. A server with Postgres was killed with `kill -9`, and its
successor logged that it took over.

Reopen when two servers of one keeper are found to run at once.
