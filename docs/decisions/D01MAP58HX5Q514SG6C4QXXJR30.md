---
id: D01MAP58HX5Q514SG6C4QXXJR30
decided: 2026-12-25T08:45:00Z
---

# Keep notifications in one addressed inbox

## Context and Problem Statement

The portal maintainers build the inbox from [notifications.md](../design/notifications.md) first.
Delivery outside the portal stays design.

## Decision Outcome

**Boundary.** A notification is one row per portal, sender and sender's key. It holds addresses: a
user, a group, an entity's owner or everyone. Each read resolves them against the current snapshot
and leaves out what the reader may not view. Action runs write theirs in the run's own transaction.
A connector sends a `notification` message through ingest once the manifest sets `notify: true`.

## Considered Options

**Alternatives.**

- One row per recipient, as Backstage stores entity notifications. A person who joins a group later
  would miss what waits on it, and one who loses access would keep the text.
- An outbox that a worker delivers. The inbox needs no delivery: committing the row is the delivery,
  so instances have nothing to send twice. An outside channel will need an outbox.
- A separate endpoint and token for notifications. Ingest already authenticates a sender and
  refuses or accepts a batch as one.
- Email, Slack or a webhook now. [D8](D01M7TCJ31Z0000000000000000.md) keeps Slack out of scope. A
  message that leaves the portal can no longer be hidden from someone who loses access, so it needs
  a rule for what it may contain first.

## Confirmation

**Evidence.** [One contract test](../../crates/seikika-store/tests/notifications.rs) runs against the
file and Postgres. The [durability acceptance](../../scripts/action-durability-acceptance.py) sends
to two instances at once. The [authorization test](../../crates/seikika-serve/tests/authz.rs) covers
people who may not view the entity and people who lose access. The
[guard](../../.seikika/guards/notifications.yaml) names them.

**Reopen** when an operator needs a channel outside the portal, when people ask to mute a sender, or
when polling costs more than a push connection would.
