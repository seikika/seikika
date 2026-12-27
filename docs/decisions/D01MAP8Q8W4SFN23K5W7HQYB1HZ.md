---
id: D01MAP8Q8W4SFN23K5W7HQYB1HZ
decided: 2026-12-25T09:35:00Z
---

# Send a title and a link outside the portal, and check access again first

## Context and Problem Statement

The portal maintainers add email and webhooks to the inbox of
[D01MAP58HX5Q514SG6C4QXXJR30](D01MAP58HX5Q514SG6C4QXXJR30.md), whose reopen trigger asked for a
channel outside the portal and for muting. [The design](../design/notifications.md#9-outside-the-portal)
holds the details.

## Decision Outcome

**Boundary.** A message outside the portal holds the title, severity, entity, sender and a link. The
portal checks again just before sending that the person could read it in their inbox now. A webhook
receives one catalog user's inbox. Requests go to public addresses only, unless the deployment allows
a host and port. An attempt whose result nobody knows is repeated only where the receiver can
recognize a repeat.

## Considered Options

**Alternatives.**

- Send the body too. It reads better in a mailbox, but it stays there after its reader loses access.
- Give each webhook its own filters over all notifications. That is a second permission model, and a
  chat room could receive what none of its members may view.
- Repeat every unclear attempt. No message would be lost, but a restart could email someone twice. The
  inbox already holds what an unclear attempt lost.
- A Slack app. [D8](D01M7TCJ31Z0000000000000000.md) keeps it out of scope. An incoming webhook needs
  no app of ours and other chat systems accept the same body.
- Write the SMTP client here. `lettre` is maintained and handles TLS, authentication and header
  encoding.

## Confirmation

**Evidence.** The [acceptance run](../../scripts/notification-delivery-acceptance.py) uses two instances,
PostgreSQL, OpenFGA and stand-ins for the mail server and the receivers. The
[guard](../../.seikika/guards/notifications.yaml) names its checks and the address test.

**Reopen** when an operator can reach receivers only through a proxy, when people miss the body often
enough to ask for it, or when unclear email attempts are common.
