---
title: Notify people in the portal
description: Show approvals and run results in each person's inbox, let connectors send messages, and pass them on by email or webhook.
availability:
  requires: [portal-notifications]
---

When a developer requests an action that needs approval, who gets the message? What happens to it after someone approves?

Everyone who signs in has an inbox. **Notifications** shows the unread count. Approvals and run results arrive automatically. A connector can also send messages, such as incidents from a paging tool.

## What people receive

| Notification | Who receives it |
|---|---|
| An action run waits for approval | Each person who can still approve it. The message disappears when the run moves on. |
| An action run ended | The person who requested it, unless they cancelled it. |
| A campaign's reminder | The owners of catalog entities that do not meet it yet. The message disappears when all of them do. |
| An announcement | Everyone who can sign in. |
| A message from a connector | The people, groups or owners the message names. |

The home page also lists approvals, runs that did not succeed and unread messages with severity `high` or `critical`, under **Needs your attention**.

People see a message only while they may view the catalog entity it is about. There are two exceptions: the result of a run always reaches the person who requested it, and an announcement reaches everyone. Group membership and ownership are read each time someone opens the inbox.

## Announce something to everyone

Portal administrators can tell everyone something, such as a planned outage. Open **Notifications**, choose **Announce**, and write a title. You can add a text, a link and a time when the banner ends.

Each person sees a banner on every page until they dismiss it. The announcement then stays in their inbox. To remove it for everyone, choose **Take back** beside it.

A program can do the same with an administrator’s sign-in: `POST /v1/announcements` with `title`, and optionally `body`, `link` and `until`.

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

Run `seikika validate .`. Generate a random token and set it on the portal server as `SEIKIKA_CONNECTOR_TOKENS=pager=TOKEN`. Separate several connectors with commas. Keep the value in your [secret store](/operators/secrets/). Then deploy the change. A portal on Postgres needs [one more setting after a manifest change](/operators/access/#roll-out-a-shared-policy-on-postgres).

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

The portal answers `202`. The owners of `service:checkout` see the message in their inbox. The portal also answers `202` when the catalog has no such entity, group or user, and then nobody sees the message. Use the ID that `GET /v1/entities` returns, such as `component:default/payments`.

- To address other people, set `to` to a list of `user:ID`, `group:ID`, `owner` or `everyone`. Every message needs an `entity`, also with `to`.
- To update a message, send the same `id` with new text. It becomes unread again. Sending an identical message changes nothing, so a retry is safe.
- To take a message back, send `{"type": "notification", "id": "incident-4413", "withdrawn": true}`.

The portal shows the title and body as plain text and displays the connector's name beside them. If the portal answers `422`, read `detail` in the response: it identifies the message and the field to fix. The whole batch is refused, so send it again after the fix.

See the [notification message reference](https://github.com/seikika/seikika/blob/main/extensions/connectors/v1.md#notifications) for every field.

## Send notifications by email

The portal can email people at the `email` of their catalog User. It needs [Postgres](/operators/instances/) and a mail server.

1. Store the mail account's password in your [secret store](/operators/secrets/) as `mail-password`.
2. Set `SEIKIKA_PUBLIC_URL` on the server to your portal's address, so that messages can link to it.
3. Add the mail server to your manifest:

```yaml
notifications:
  email:
    from: Portal <portal@example.com>
    server: smtps://mail.example.com
    username: portal
    password: ${secret:mail-password}
```

Run `seikika validate .` and deploy. A new mail or webhook channel sends only what arrives after the portal has started with it.

For a server that uses STARTTLS, write `smtp://` instead of `smtps://`. For a mail server on the portal's own machine, such as `smtp://127.0.0.1:25`, the portal does not use encryption. If you set `username`, that server must accept a password without it.

The portal signs in to the mail server with the user name and password. It cannot use OAuth. Google Workspace accepts an [app password](https://knowledge.workspace.google.com/admin/gmail/send-email-from-a-printer-scanner-or-app). Microsoft has announced the [end of password sign-in for SMTP](https://techcommunity.microsoft.com/blog/exchange/updated-exchange-online-smtp-auth-basic-authentication-deprecation-timeline/4489835) in Exchange Online, so with Microsoft 365 use a mail relay that accepts a password.

The account must be allowed to send as the `from` address. **Operations** counts an email as sent when the mail server accepts it. If the address does not exist, the server may accept the email and then return it to the `from` address, so use one whose mail someone reads.

People receive messages of `high` and `critical` severity. Set `severity: normal` to send more. An email leaves about 15 to 20 seconds after the message arrives. The portal does not email a message addressed to `everyone`, and it sends one person about 20 emails an hour at most.

## Send notifications to Slack or another system

A webhook receives the inbox of one catalog user. Create a user for the channel and give it only the groups and permissions its readers have. Whatever that user may view reaches the channel.

```yaml
notifications:
  webhooks:
    - name: chat
      url: ${secret:chat-webhook-url}
      format: slack
      inbox: user:chat-bot
      severity: high
    - name: events
      url: ${secret:events-url}
      secret: ${secret:events-signing-key}
      inbox: user:events-bot
```

- `inbox` must be the user's exact ID. In a portal built from Backstage catalog files, a user without an email is `user:default/chat-bot`. `seikika validate` does not check that the user exists.
- Announcements and other messages to `everyone` also go to webhooks. An announcement has `normal` severity, so a webhook with `severity: high` leaves it out.
- `format: slack` posts text to a Slack incoming webhook. The webhook's address works like a password, so keep it in your secret store.
- Mattermost accepts the same format at the address of its own incoming webhooks.
- Without `format`, the portal posts a signed JSON event. Check its signature with a [Standard Webhooks](https://github.com/standard-webhooks/standard-webhooks) library. An event can arrive again after a failure, with the same `webhook-id`.

Create a signing key and store it for both sides:

```bash
echo "whsec_$(openssl rand -base64 32)"
```

The portal posts only to `https` addresses on the public internet and does not follow redirects. To allow a receiver inside your network, set `SEIKIKA_NOTIFY_INTERNAL=hooks.internal:8443` on the server. Separate several receivers with commas. If a receiver or mail server has a certificate from your own authority, set `SSL_CERT_FILE` on the server to a PEM file that holds that authority's certificate and the public ones you still need.

## Know what leaves the portal

An email or webhook holds the title, severity, entity and sender, and a link to the portal. The message body stays in the portal, because you cannot take back an email when someone loses access. The portal checks access again just before it sends. The result of a run goes to the person who requested it without that check.

Open **Operations** to see what each channel sent in the last day and its latest problem. A message that could not be sent is still in the inbox.

## Mute a sender

People choose **Mute** beside a connector's message. Its messages then stay under **All**, are not counted as unread, and are not emailed. The **Settings** link in the inbox lists muted senders and turns email off. People cannot mute approvals, run results and reminders.

## Read the inbox elsewhere

Run `seikika notifications` for your unread messages, or add `--all` for everything. Agents can call the `list_notifications` tool. Programs can read `GET /v1/notifications`.

## Limits

The portal keeps a message for 90 days and the newest 2,000 messages from each connector. An approval request stays until the run moves on. An open page checks for new messages every 30 seconds.
