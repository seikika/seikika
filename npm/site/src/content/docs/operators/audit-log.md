---
title: See who did what
description: Read the audit log of a portal, choose who may read it and how long it is kept, and copy it to your company's log system.
availability:
  requires: [audit-log]
---

A served portal records who signed in, who changed something, and who was refused. The log needs no setup. With Postgres, administrators read it in the portal. Every portal also writes it to the server's output.

## Read the log

As a portal administrator, open **Audit log** under **Administration**. Filter by what was tried, its result, who did it, and to what. Open an event to see its request and address.

The command line reads the same log:

```bash
seikika audit --url https://portal.example.com --outcome refused
seikika audit --url https://portal.example.com --target component:default/checkout
```

Set `SEIKIKA_TOKEN` to an [access token](/operators/access/#issue-a-personal-access-token) of an administrator first. `seikika audit --help` lists the other filters. The API is `GET /v1/audit`.

## What is recorded

| Event | When |
|---|---|
| `sign-in`, `sign-out` | Somebody signed in or out in the browser, or tried to |
| `token.create`, `token.revoke` | An access token was made or revoked |
| `action.run`, `run.decide`, `run.cancel`, `run.verify`, `run.finish` | An action was requested, approved or rejected, cancelled, checked again, or ended |
| `field.write` | A field was changed in the portal |
| `policy.change` | A portal with Postgres began to serve another configuration |
| `access.change` | With Postgres: somebody became or stopped being an administrator, got another permission on the portal itself, or joined or left a group that reads this log. Everybody is named |
| `connector.resync`, `entity.refresh`, `plan.compare` | Somebody asked for a new read of a source, or compared a configuration |
| `announcement.send`, `announcement.withdraw`, `decision.record` | An announcement or a decision on a standard |
| `surface.token` | Somebody asked for a token of a [surface](/operators/surfaces/) |
| `audit.read` | Somebody read this log. Recorded once an hour for each reader |
| `read` and other names | Somebody was refused, also over MCP |

Each event has a time, a person, a target, and one of four results:

| `outcome` | Meaning |
|---|---|
| `success` | It was done |
| `refused` | The person was not known or not allowed. `reason` says which |
| `failed` | It was allowed and did not work, or there is no such thing. With the reason `store-unavailable` or `run-store-unavailable`, look whether it happened |
| `unknown` | It may have happened: the caller left before the answer, or an action ended and nothing checked its effect |

An event says which field was changed, not to what. It never holds a field's value, an action's input, the text of a note, or a credential. An access token appears as the ID that `seikika token list` prints. If somebody puts an access token in an address by mistake, the log says `[credential]` in its place. It recognizes the tokens of the portal and of common code hosts, not every password.

A person who is not in the catalog appears as `subject:` and the name that your identity provider gave.

When somebody asks for an entity that is hidden from them, the portal answers as if it did not exist. The log says `refused` with the reason `hidden`. So the log can name entities that its reader may not see.

## Choose who reads it and for how long

Without any setting, portal administrators read the log and the database keeps it for 400 days. In a portal without an [authorization model](/operators/access/#configure-permissions), everyone is an administrator. To change this, add `audit` to `seikika.yaml`:

```yaml
audit:
  days: 180
  readers: [group:security]
```

Members of the groups under `readers` read the log without becoming administrators. The model needs a `member` relation on `group`. Changing `audit` is a [policy change](/operators/access/#roll-out-a-shared-policy-on-postgres) like any other.

Events hold logins and network addresses. Choose `days` to match your company's rules for such data. **`days: 0` removes the events that the database has** and stores no more. Only events about access tokens and changed configurations stay, for 400 days. The server's output still has all events.

## Copy it to your log system

There are two ways. Use the first if you already collect the server's output.

**From the server's output.** Each event is one line with the target `seikika::audit`. Its field `record` holds the event as JSON. With `SEIKIKA_LOG_FORMAT=json`, the whole line is JSON. The lines appear even when `RUST_LOG` is set to `warn`. Events of `seikika token` are missing here, because that command writes to the database directly.

**From the database.** Make a token that can read the log and nothing else. The user must be an administrator or in a group under `readers`:

```bash
seikika token create --user sam@example.com --label "Log export" \
  --scope audit:read --expires-in 90d
```

Then run this on a schedule, with that token in `SEIKIKA_TOKEN`:

```bash
seikika audit --url https://portal.example.com --after "$LAST" -o json
```

It prints one event on each line, the oldest first. Start with `LAST=0`. After each run, save the `seq` of the last line and go on from it. No event is skipped, even when several instances write at once. Remove duplicates by `id` if a run was interrupted.

## Test it

1. Sign in as somebody who is not an administrator and try to change a field.
2. Wait about 10 seconds. The portal collects refusals that are alike and stores them as one event with a `count`.
3. Run `seikika audit --url https://portal.example.com --outcome refused --limit 5`. The first line names that person.

If the page is missing, open `GET /v1/me` as yourself. `"audit":true` means you can read the log. The command answers `no-audit-log` when the portal has no Postgres or `days` is 0.

## What the log cannot tell you

- **Who looked at what.** Reads that succeed are not recorded, except of the log itself. An answer that leaves out some fields is not a refusal.
- **Sign-ins at a proxy.** When a proxy in front of the portal signs people in, the proxy has that record.
- **Who made a token.** `seikika token` works on the database, so the event names the database role and the account that ran the command. The account is what that computer says.
- **Changes by somebody who can write to the database.** They can change the log too. Copy it to a system that they cannot change.
- **Which connector changed an administrator.** `access.change` says who gained or lost what. The records of the connector say where that came from. Records that a connector sends are not events.
- **Everything during a flood.** The portal lists at most 20 different refusals of one person in 10 seconds, and 200 of everyone. It counts the rest in events with the reason `too-many-to-list`. A change that was made, or may have been, is always listed by itself.
- **The last seconds before a crash.** Refusals wait up to 10 seconds before they are written, and a change is written just after it happens. A normal stop writes all of them first.

A log that cannot be written stops no change, and no administrator from losing that right. `seikika token revoke` works too and prints a warning. Only `seikika token create` is refused.

Meanwhile the portal keeps up to 10,000 events in memory and stores them later. If it must drop some, it records `audit.gap` with their number. The metric `seikika_audit_lost_total` counts them, and the alert `SeikikaAuditLost` watches it. The dropped events are still in the server's output.

An event's `address` is where the connection came from. Behind a proxy that is the proxy. `forwarded_for` holds the last five addresses of the `X-Forwarded-For` header. Trust them only if your proxy replaces what clients send. Refusals that differ only in this header are one event, with the addresses of the first.
