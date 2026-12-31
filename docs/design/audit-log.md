# Audit log

*Status: built ([D01MB0XAJSG9ZW74CKQA48QX1SQ](../decisions/D01MB0XAJSG9ZW74CKQA48QX1SQ.md)). About the box.*

A served portal records who did what, to what and with what result. The
[operator guide](../../npm/site/src/content/docs/operators/audit-log.md) covers its use. This page covers how it works
and what it leaves out.

## 1. From a request to an event

| Step | Where | What happens |
|---|---|---|
| 1 | `audit::layer` | Finds the rule of the route: the event's name, and whether only refusals count |
| 2 | `access`, `signin` and the routes | Add who it is, and names such as the field or the run. `audit::note` reaches the event of the request that runs |
| 3 | `audit::layer` | Reads the result from the answer: the status, and the code that `routes::problem` attached |
| 4 | `audit::write_loop` | Finds out whether a missing entity is hidden, joins events that are alike, prints and stores them |

An unlisted route that changes something is recorded as `change`. A request that is dropped before its answer is
recorded with `unknown`. An MCP tool call runs as a request of its own, and its event says `mcp`.

The portal's pages read through `/v1/graphql`, several things in one request. Such a request is a read, not a change.
Each part of it that is refused leaves an event of its own, which names the operation, also when the answer as a whole
is a success.

Three kinds of event come from no request. `token.create` and `token.revoke` are written by the command, in the
transaction that changes the token. `policy.change` and `access.change` are written with the publication of the
snapshot. `run.finish` follows the record of the run.

## 2. A hidden entity is answered like a missing one

The answer carries a mark that only the server sees. The caller's status and body are the same in both cases. The routes
ask OpenFGA about an entity that does not exist too, so the time does not tell the two apart by a missing check. OpenFGA
itself needs up to a millisecond longer for an entity that it has tuples of. After the answer, the writer looks the entity up in the snapshot and decides between `hidden` and `not-found`. A refused
read of an entity that does not exist is not recorded.

## 3. What an event may hold

Names from the catalog and the manifest, codes, ids and counts. Text from outside passes `plain`, which cuts it at 300
bytes, replaces control characters and those that change the order of others, and puts `[credential]` where a token with
a known form stood. Of `X-Forwarded-For` only addresses are kept. A person who is not in the catalog is filed under
`subject:` and their name elsewhere, because that name could be `user:` and another person's login. A refused credential is described by its kind.
Only an access token has an id, the start of its hash, which `seikika token list` prints as well.

## 4. Load and outages

| Case | What happens |
|---|---|
| A success | Stored at once. The answer waits for it, two seconds at most |
| Something that may have happened, such as when the caller left | Stored at once, as an event of its own |
| Refusals and other failures | Joined over ten seconds by person, event, target and reason |
| A flood | 20 different events for each person and 200 in all, in ten seconds. The rest is counted |
| The log cannot be written | Publications and revoked tokens go on without it: their event is written under a savepoint and waits in memory after a failure. Creating a token is refused. After a first failure no change waits for its event |
| One event is refused by the database | The others are stored without it. It is counted as lost |
| Postgres does not answer | Up to 10,000 events wait. Then the oldest are dropped, counted in `seikika_audit_lost_total`, and an `audit.gap` event says how many |
| The server stops | What waits is stored first, five seconds at most |
| It crashes | Up to ten seconds of refusals are lost, and a change whose event was on its way |
| Many people read the log | Two at a time, for five seconds at most. The others get `503` after three seconds, and the portal keeps its other connections |
| An instance with another policy starts | It removes nothing. Only the instance whose policy the database serves decides how long events are kept |

An event has an id, so a second try after a lost confirmation adds nothing. Places in the log (`seq`) are given under a
lock that is held until the commit. A reader who asks for what came after a place therefore misses nothing.

## 5. Reading

`GET /v1/audit`, `seikika audit` and the page **Audit log** answer administrators and the members of the groups in `audit.readers`. The scope `audit:read` allows
nothing else, and the scope `read` does not include the log, so a surface cannot read it. Reading is recorded once an
hour for each reader.

With `until`, reading starts from the first event a day after that time, not from the newest. An event that was stored
more than a day after it happened is then left out, which takes a database that was away for that long. `after=0`
without `until` gives all.

## 6. What it leaves out

- Reads that succeed, and parts that an answer leaves out.
- Sign-ins that a proxy does before the portal.
- Proof against somebody who can write to the database. A copy in another system is the answer to that.
- Who ran `seikika token`, beyond the database role and what the computer says.

## 7. Compared with Backstage

| | Backstage's auditor service | Seikika |
|---|---|---|
| Who writes an event | The code of each plugin | One layer for all routes |
| Where it goes | The log, or a log of its own | The log, and a table |
| Reading it | With the company's log system | In the portal, by API and command, or with the company's log system |
| Severity | Four levels, mapped to log levels | None. The result and the event's name select |
| Plugins of your own | Can write events | A surface's own requests are recorded only when the portal refuses them |

## Sources

- [Backstage, auditor service](https://backstage.io/docs/backend-system/core-services/auditor), read 2026-12-29.
- Backstage's [auth backend](https://github.com/backstage/backstage/blob/master/plugins/auth-backend/src/service/router.ts)
  and [permission backend](https://github.com/backstage/backstage/blob/master/plugins/permission-backend/src/service/router.ts)
  routers, read 2026-12-29.
