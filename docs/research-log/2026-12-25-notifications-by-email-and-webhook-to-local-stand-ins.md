---
date: 2026-12-25
---

# Notifications by email and webhook to local stand-ins

Delivery outside the portal, as in [notifications.md §9](../design/notifications.md#9-outside-the-portal),
held its rules in `scripts/notification-delivery-acceptance.py`. Two servers shared PostgreSQL 16 and
used OpenFGA 1.22.1. The mail server and the receivers were stand-ins on the test machine, over TLS with a
certificate authority made for the run. Nothing was sent to a real mail server, Slack or anyone else.

| Question | Result |
| --- | --- |
| Who is emailed? | A message to a team reached its members, nested team included, once each although both servers took it. A person named in a message who may not view the repository got nothing |
| What leaves? | The title and a link. The body and the connector's link were in no email and no request |
| Is the signature right? | It equals one computed separately in Python. A unit test uses a published example of the scheme |
| Can a title ping a channel? | `<!channel>` arrives at the Slack receiver as `&lt;!channel&gt;` |
| Does muting work? | A muted connector's message is not emailed or counted, and stays under All. Turning email off holds on the other server |
| What if a receiver fails? | 503 and SMTP 451 are tried again with the same `webhook-id`. A redirect is not followed. The same receiver under a host name nobody allowed gets no request |
| What if a server stops while sending? | After SIGTERM it finishes and records the message. After SIGKILL the signed event is repeated with the same id, and the Slack message is not |

Not tested: a real mail provider or Slack workspace, STARTTLS against a remote server, and a network
that needs a proxy.

**Third-party review** (D01M9DTZ6P8F44KYTRDCZH15QMB), crates new to `Cargo.lock`, linked into the
server and distributed with it: `lettre` 0.11.26 (MIT), `email-encoding` 0.4.4 (MIT or Apache-2.0), `nom` 8.0.0
(MIT) and `quoted_printable` 0.5.2 (0BSD). Their licenses permit this use with the notices that
releases already collect. Reviewed by the Claude session that made the change, for the maintainer
to confirm in the pull request. The Standard Webhooks specification is followed, and none of its code is copied.

Slack's documentation site was blocked in this session. The escaping of `&`, `<` and `>` and the
`text` field follow Slack's long-standing format from memory, so check them against Slack before a
release that promises support.
