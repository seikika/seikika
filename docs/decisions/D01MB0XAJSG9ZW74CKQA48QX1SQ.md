---
id: D01MB0XAJSG9ZW74CKQA48QX1SQ
decided: 2026-12-29T12:46:14Z
---

# Record security-relevant events at the edge of the API, in Postgres and in the log output

## Context and Problem Statement

This is operator work, top-down, about the box: a portal has to say who did what. It was decided in a coding session
and awaits the owner's review in the pull request.

**Problem.** The v1 spec promised an `audit` table, and nothing wrote one. Runs kept who approved them, and a changed
field kept its author. Sign-ins, refusals and access tokens left no trace of who. Evaluators who compared portals named
this as a reason to refuse Seikika.

Backstage has an auditor service. A plugin calls it for each event, and it writes a line to the log. Its documentation
describes no store, retention or page to read the events. At the time of reading, the auth backend's router calls it for
one event, the revocation of offline sessions, and the permission backend's router does not call it.

## Decision Outcome

One layer around all routes records what a request tried and what came of it. The routes add who and what.

| Question | Answer |
|---|---|
| What is recorded? | Each change, sign-in, action and decision, and each refusal. Not each read that succeeds |
| What about a route that nobody listed? | A change is recorded as `change`, a refused read as `read`. Forgetting a route leaves a vague event, not a gap |
| What does an event hold? | Names and codes. Never a value, an input, a text that somebody wrote, or a credential |
| A hidden entity? | The caller gets the same answer as for a missing one. The event says `hidden`, which is found out after the answer |
| Where does it go? | To a table in Postgres and, as a line, to the server's output |
| Must it be stored before the answer? | A success waits for it up to two seconds. A database that is away stops no answer: events wait in memory, and those that are dropped are counted |
| And a flood? | Refusals that are alike become one event with a count. There is a limit for each person and one for all. What happened, or may have, has no limit |
| May the log stop a change? | No, because it could then keep a right that somebody should lose. Only a new access token needs its event |
| Who reads it? | Administrators, and the groups that `audit.readers` names |
| For how long? | `audit.days`, 400 when it is left out |
| How does it leave? | As lines of the output, or page by page after a place, with a token that has the scope `audit:read` |

Tokens, a changed configuration and changed administrators are recorded in the transaction that makes the change,
because no request does them. If that fails, the change is made and the event is stored later.

## Considered Options

| Option | Why not |
|---|---|
| Let each route write its events, as Backstage's plugins do | A new route is silent until somebody remembers |
| Only the log output | A company without a log system has nothing to read, and the evaluators asked for that |
| Only the table | A company's log system would have to ask for it, and a portal without Postgres would have none |
| Refuse a change that cannot be recorded | An outage of the table would stop the portal. The output has the event in any case |
| Record each read that succeeds | It costs a write for each read and buries what matters. The request log has them |
| A chain of hashes | Whoever can write to the database can write a new chain. A copy elsewhere protects better |

## Consequences

Operators answer who approved, changed or tried something without reading several tables. The log holds logins and
network addresses, and names of entities that its reader may not see. A person who can write to the database can change
it. Each change costs one more write.

## Confirmation

[Tests of the layer](../../crates/seikika-api/src/audit/tests.rs) compare a hidden with a missing entity, look for
secrets in events, flood the log and take its table away. Three reviewers who had not seen the reasoning then attacked
a running portal, and their findings became tests.
[Tests of the table](../../crates/seikika-store/tests/audit.rs) follow it while several writers add to it.
[What was run](../research-log/2026-12-29-audit-log.md)

**Reopen** when an operator must prove that nobody changed the log, or must record successful reads.

## More Information

- [Design](../design/audit-log.md)
- [Backstage: auditor service](https://backstage.io/docs/backend-system/core-services/auditor), and
  [the auth backend's router](https://github.com/backstage/backstage/blob/master/plugins/auth-backend/src/service/router.ts),
  read 2026-12-29.
