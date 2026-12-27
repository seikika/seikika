---
id: D01M8X0H9P09W6332VHGZZ5RQXN
decided: 2026-12-03T18:00:00Z
---

# Federated reads fail fast, remember, scope their tokens and cost little when unchanged

## Decision Outcome

The federated-storage acceptance cases found five limits, and the load runs found more. These
rules close them.

1. **A child whose store is down answers 503 at once.** A Postgres pool waits at most 2 s for a
   connection (`ACQUIRE_TIMEOUT`); a 503 carries `Retry-After: 2` (RFC 9110 §10.2.3). Startup
   retries the first connection for up to 30 s, so a server started beside its database does not
   exit.
2. **A read that races a publication is retried, not refused.** The coherent-read check runs the
   read again, up to four times over about 375 ms, against the snapshot that publication
   produced. It answers 503 only if the permissions still disagree. A revision check that cannot
   reach Postgres answers 503 at once rather than retrying.
3. **Within a fenced read, a Postgres portal caches decisions.** Before, the decision cache was
   off in Postgres mode, so a report read cost one OpenFGA check per entity. Now the coherent-read
   check runs the handler inside a fence that names the snapshot and permission generation it
   checked. The cache is used only inside such a fence, and keyed by both. The tuples OpenFGA
   reads are written with the publication head in one transaction, and the head only moves
   forward. So an answer cached at generation G is an answer at G.

   Concurrent reads share the cache as it fills. The first read to miss a tuple asks OpenFGA,
   and the others wait for its answer instead of asking again. A read that fails or is
   cancelled gives up its claims, and the waiting reads ask for themselves. Before this, every
   reader of a new snapshot ran every check: eight readers of 600 services took 5–8 s for their
   first answers.
4. **A served parent remembers what it accepted.** Each source's accepted publication is kept at
   `<state dir>/served/<portal>/publications/<sha256 of the key>`. The file holds one line of
   metadata, then the bytes as the child sent them, and is replaced by an atomic rename with mode
   0600. On start the parent restores it only if the digest matches, the source's identity
   (path, url, token variable, git, ref, command, env) is unchanged and any pinned digest still
   holds. The rewind check and the last good copy therefore survive a restart. A 401 or 403
   deletes the file. An offline report remembers nothing.
5. **A parent's read token can be scoped and can expire.** A token limited to `report:read`
   authenticates only `GET`/`HEAD` on `/v1/views/report` and `/v1/views/report/children/{key}`;
   anything else, MCP included, is 403 `insufficient-scope` (RFC 6750 §3.1). An expired token is
   401 `token-expired`. Responses to an expiring token name the expiry (`seikika-token-expires`),
   and the parent warns on the source's entry seven days ahead. Static tokens take
   `subject=token;scope=report:read;expires=<RFC 3339>` in `SEIKIKA_PATS`; stored tokens take
   `seikika token create --scope report:read --expires-in 90d` (migration `0006_token_scope`).
   A token store that cannot be read answers 503 `credentials-unavailable`, never 401, because a
   parent withdraws a child's publication on a 401.
6. **An unchanged report costs a 304 without being built.** The live report's ETag hashes what
   the body is made from, not the body:
   - the snapshot, epoch and policy;
   - the viewer and their entity access;
   - the federation status;
   - each visible source's entry, with its digest in place of its report;
   - the decisions, worked out from child reports borrowed in place.

   The 304 path copies and serializes no child report.
7. **The nested tree stays the default; summaries are opt-in.** `?children=summary` returns each
   child's entry and publication block without its report, and `/v1/views/report/children/{key}`
   returns one child in full. The full tree stays the default because the v1 report contract,
   the UI and parents of parents depend on it. This departs from the earlier proposal to make
   summaries the default.
8. **A command source runs in its own process group,** and the group is killed when the read
   ends, so nothing the command started outlives it or holds its output open.

## Considered Options

Rejected:

- An unbounded pool wait. It made a parent's read time out instead of seeing the outage.
- A render cache keyed by time. A parent polling every few seconds would never hit it.
- Splicing pre-serialized child reports. Composition rewrites deep trees (`sourceTree`) and
  reads every child's decisions, so it needs the parsed reports.

## More Information

Extends [federated storage](./D01M8WVY9E7G9NKSNS232FAKY7T.md). See
[federated storage](../design/federated-storage.md) §8–§10 and
[the load experiment](../../experiments/federation-load/README.md).
