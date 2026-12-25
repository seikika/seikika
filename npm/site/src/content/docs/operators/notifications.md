---
title: Notify people in the portal
description: Show approvals and run results in each person's inbox, and let a connector or another system send its own messages.
availability:
  requires: [portal-notifications]
---

Everyone who signs in to a portal has an inbox. The **Notifications** link shows how many messages are unread. Approvals and run results arrive without configuration. You can also let a connector send messages, such as incidents from your paging tool.

## What people receive

| Notification | Who receives it |
|---|---|
| An action run waits for approval | Each person who can still approve it. The message disappears when the run moves on. |
| An action run ended | The person who requested it, unless they cancelled it. |
| A message from a connector | The people, groups or owners the message names. |

People see a message only while they may view the catalog entity it is about. Group membership and ownership are read each time someone opens the inbox.

## Let a connector send messages

Add `notify: true` to the connector in your manifest. This example declares a remote connector that sends messages and supplies no records:

```yaml
connectors:
  - name: pager
    package: custom:pager
    runtime: remote
    records: []
    notify: true
```

Run `seikika validate .`. Generate a random token and set it on the portal server as `SEIKIKA_CONNECTOR_TOKENS=pager=TOKEN`. Separate several connectors with commas. Keep the value in your [secret store](/operators/secrets/). Then deploy the change.

## Send a message

Set `PORTAL_URL` to your portal's address and `CONNECTOR_TOKEN` to the token. Save the message as `message.json`:

```json
[{
  "type": "notification",
  "id": "incident-4413",
  "entity": "service:checkout",
  "title": "Checkout is failing one request in five",
  "severity": "critical",
  "link": "https://status.example.com/4413"
}]
```

Then send it:

```bash
curl --fail-with-body "$PORTAL_URL/v1/ingest" \
  -H "Authorization: Bearer $CONNECTOR_TOKEN" \
  -H "Content-Type: application/json" \
  --data @message.json
```

The portal answers `202`. The owners of `service:checkout` see the message in their inbox.

- To address other people, set `to` to a list of `user:ID`, `group:ID`, `owner` or `everyone`.
- To update a message, send the same `id` with new text. It becomes unread again. Sending an identical message changes nothing, so a retry is safe.
- To take a message back, send `{"type": "notification", "id": "incident-4413", "withdrawn": true}`.

The portal shows the title and body as plain text and displays the connector's name beside them. If the portal answers `422`, read `detail` in the response: it identifies the message and the field to fix. The whole batch is refused, so send it again after the fix.

See the [notification message reference](https://github.com/seikika/seikika/blob/main/extensions/connectors/v1.md#notifications) for every field.

## Read the inbox elsewhere

Run `seikika notifications` for your unread messages, or add `--all` for everything. Agents can call the `list_notifications` tool. Programs can read `GET /v1/notifications`.

## Limits

The portal keeps a message for 90 days and the newest 2,000 messages from each connector. An approval request stays until the run moves on. An open page checks for new messages every 30 seconds.

Messages stay in the portal. Seikika does not send them by email or chat, and people cannot mute a sender.
