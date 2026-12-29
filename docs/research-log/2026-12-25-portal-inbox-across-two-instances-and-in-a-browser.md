---
date: 2026-12-25
---

# Portal inbox across two instances and in a browser

The inbox from [notifications.md §8](../design/notifications.md#8-the-inbox-as-built) holds its
rules in the runs below. Nothing was sent outside the test machine.

| Question | How | Result |
| --- | --- | --- |
| Do two instances send twice? | `scripts/action-durability-acceptance.py` with PostgreSQL 16: the same connector message to two servers at once, eight times. Then an approval and a recovered run | One notification for each. Reading it on one server reads it on the other. A resend stays read |
| Do revisions appear in order? | Four writers and a reader on one database (`crates/seikika-store/tests/notifications.rs`) | No lower revision appeared after a higher one |
| Who sees a notification? | `crates/seikika-api/tests/authz.rs` with OpenFGA 1.22.1: repositories visible to their owners only | A person named in the message who may not view the repository sees nothing, and the unread count is 0. Removing someone from the team removes what they saw |
| Is a connector's text safe to show? | `scripts/ui-notifications.cjs` with Chromium: a title with an `img` tag and an event handler, and a body with a Markdown link | Both appear as written. The page has no image and no added link |
| Does the guide work? | The [guide](../../npm/site/src/content/docs/operators/notifications.md)'s manifest and message, sent with a connector token | 202, and `seikika notifications` shows it to the owner only. An `ftp` link gets 422 and names the field |

The guide's portal ran without an authorization model, so its read used the development sign-in.
