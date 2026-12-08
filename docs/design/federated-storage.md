# Federated Storage: Layers That Keep Their Own Data

*Status: built (D01M8WVY9E7G9NKSNS232FAKY7T; load fixes D01M8X0H9P09W6332VHGZZ5RQXN). This document is about the box: how Seikika
remembers inputs, carries publications between portals and reports how fresh they are. It adds no
tool.*

## 1. Conclusion

Federation does not depend on where a portal keeps its data. Every portal, whatever its store,
publishes one thing to its parent: its **report publication**, a JSON document that now says
which portal produced it, from which input version of which store, and how old its oldest
observation is. A parent reads that publication over one of four transports and decides who in
the parent may see it. The child decides what the parent's reader may see in the first place.
Neither side queries the other's store, and neither side's authorization model has to be loaded
by the other.

| Question | Answer |
|---|---|
| Can one team use Postgres, another a repository, a third its own storage? | Yes. A served portal keeps its inputs in memory, in Postgres or in an **adapter process** (protocol 1, §4). A repository portal keeps none: its publication is a committed `report.json`. One contract test holds memory, the SQLite reference adapter and Postgres to identical inputs. |
| How does a parent read a child? | `federation.reportSources`, by **path**, **git** (a file at a ref of a local or remote repository), **url** (a served child's `/v1/views/report`) or **command** (anything that prints the publication) (§5). |
| Who sees what? | **Effective visibility = child ceiling ∩ parent audience.** The child shapes its report for the principal behind the parent's token; the parent's `audience` (public, members, a group, admins) decides which of its own viewers see that source (§6). |
| How is it kept fresh? | Each source refreshes on its own interval (`refresh`, default 60s) with conditional reads, so an unchanged child costs a 304. Every publication carries `asOf`; a parent's `asOf` is the oldest below it that the viewer can see, and `maxStaleness` marks old data stale even when the read just succeeded (§7). |
| How is it kept accurate? | A parent refuses a publication that goes back: an older input version in the same store **epoch**, or a git commit that does not descend from the one it accepted. A new epoch is a reset, counted and shown. A `digest` pins exact bytes. A failed read keeps the last good publication and says why; a 401 or 403 withdraws it (§7). |
| Did we test it? | `scripts/federation-storage-acceptance.py` builds a six-portal company over Postgres, SQLite through an adapter, memory, a git repository and a bucket, then runs 26 cases on auth, freshness, accuracy, performance and operations. All pass (§9). A load experiment holds it to ten bars set before the first run: seven pass (§9.1). |

Load testing found five limits, and the fixes for them are built (D01M8X0H9P09W6332VHGZZ5RQXN):
- a child whose Postgres is down answers 503 with `Retry-After` within about 2 s;
- a parent remembers what it accepted across a restart;
- an unchanged report costs a 304 that is never built, and summaries are one query away;
- a parent's read token can be limited to the report and can expire;
- a command source's whole process group is killed.

Under load, seven of ten pre-registered bars pass, up from four. The three that fail measure the
bar's own flaws, shown by diagnostics (§9.1). What is left (§10): the propagation delay is the sum
of the refresh intervals, command and git sources trust their bytes, and the first read of a new
snapshot costs one authorization check per entity.

## 2. How data moves today

This section explains the movement that existed before this design, because the rest builds on
it.

**Inside one served portal.** Connectors and people write **inputs** (raw records per connector,
and native values set in the portal) into a **store**. The store has an **input version** that
every write advances. The server reads a snapshot of all inputs, runs the manifest's pipeline in
memory (match, derive, score, authorization tuples) and publishes the result under a snapshot
id, `<input version>.<manifest hash>`. Derived state is never written back; a restart recomputes
it. Reads answer from the published snapshot, filtered by the portal's OpenFGA model for the
caller. Before this design the stores were memory (lost on restart) and Postgres
(`--database-url`).

**A repository portal.** A team that runs no server runs `seikika report` in CI and commits
`.seikika/report.json` (and a ratchet baseline). That file is the portal's whole state.

**Between portals.** No portal queried another at runtime. A parent read its children in three
ways: by cloning the children's repositories and reading their committed reports (8 MiB cap), by
reading them through the GitHub API, or from `federation.reportSources`: report files staged next
to the parent at build time (16 MiB cap), read **once per server start** and never refreshed. A
parent shows each child's report as a nested, source-labelled entry, and keeps its own
authorization: a child report was visible to the parent's admins unless marked `public`.

**Credentials.** Personal access tokens are `tbx_` plus 48 hex digits, given to the server as
`SEIKIKA_PATS=user=token`; connectors push with `SEIKIKA_CONNECTOR_TOKENS`. Neither has scopes or
expiry. `GET /v1/views/report` returns the report as the caller may see it.

The gaps this design closes: a parent could not read a *served* child, could not refresh what it
read, could not tell an old publication from a new one, and had one audience (admins or everyone)
for all children.

## 3. The model

```
company (memory)                 audience per source; reads on its own clock
├── division (memory)  ← url ───  token principal: division-reader
│   └── payments (Postgres) ← url  child shapes its report for that principal
├── platform (no server) ← git ── .seikika/report.json at main
├── data (SQLite adapter) ← url ─ token principal: company-reader
└── ml (bucket)       ← command ─ newest report.json.<n> in a bucket
```

Three rules hold the graph together.

1. **Storage is invisible above the store.** A parent can see which kind of store produced a
   publication (`publication.store`) and its epoch, but nothing it does depends on that.
2. **The publication is the only interface.** Everything a parent knows about a child, it knows
   from one JSON document, read over a transport the child chose to offer.
3. **Each edge is authorized twice, by its two owners.** The child decides what the parent's
   principal may see; the parent decides which of its own principals may see that. Nothing
   crosses an edge that either owner refused.

## 4. Storage

A served portal picks one store; nothing else changes.

| Store | Start it with | Durable | Epoch | Use when |
|---|---|---|---|---|
| Memory | `seikika serve` | No: a restart is a new epoch, and connectors push again | `process-<pid>-<start>` | Fixtures, previews, children that re-ingest cheaply |
| Postgres | `--database-url` | Yes | `postgres-<uuid>`, drawn when the schema is created: a restore from a backup keeps it, a schema created anew (another cluster, a dropped database) draws a new one | The default for a shared portal |
| Adapter | `--store-command "python3 sqlite_store.py inputs.sqlite"` | The adapter's business | Chosen by the adapter, kept with its data | A team keeps its inputs somewhere Seikika doesn't ship |
| None | `seikika report` in CI | The repository | Git history | A repository portal |

**The adapter protocol** (`crates/seikika-store/src/exec.rs`) is one JSON request per line on
standard input and one JSON answer per line on standard output:

| Request | Answer |
|---|---|
| `{"op":"hello","protocol":1}` | `{"protocol":1,"name":"…"}` |
| `{"op":"apply","connector":"c","changes":[…]}` | `{"version":n}` |
| `{"op":"put_native","values":[…]}` | `{"version":n}`, or `{"conflict":"…"}` |
| `{"op":"version"}` | `{"version":n}` |
| `{"op":"snapshot"}` | `{"version":n,"records":[…],"native":[…]}` |
| `{"op":"epoch"}` | `{"epoch":"…"}` |

Each `apply` and `put_native` is atomic and advances the version by one. `put_native` follows
the memory store's revision check. Seikika sorts every snapshot itself, so an adapter's row
order never reaches derived state, and refuses a snapshot answer without its `records` and
`native`. Every adapter process, the first and each restart, must answer `hello` with protocol 1.
An answer is one line of at most 1 GiB. A call that is cancelled after its request was sent (a
client that disconnects) kills the process, so its late answer is never read as the next call's.

When the adapter process dies, Seikika starts it again, and retries only what is safe to retry:

| What failed | Retried on a fresh process? | Why |
|---|---|---|
| The request could not be written | Yes | The adapter never saw it |
| A read (`hello`, `version`, `snapshot`, `epoch`) got no answer | Yes | Reads have no effect |
| A write got no answer | No: the call fails with "exited" | The adapter may have applied it; sending it again could apply it twice |

The reference adapter, `examples/federated-storage/adapters/sqlite_store.py`, keeps inputs in
SQLite with WAL and one transaction per write; about 150 lines of Python.

## 5. Publication and transports

`GET /v1/views/report` now adds a `publication` block to the report:

```json
"publication": {
  "portal": "payments",
  "snapshot": "6.9f3c…",
  "inputVersion": 6,
  "epoch": "postgres-16384",
  "store": "postgres",
  "asOf": "2026-12-03T02:29:05Z"
}
```

`asOf` is the oldest `observed_at` among the portal's inputs, or the oldest `asOf` among the
children the caller can see, whichever is older. `seikika report` stamps the same block on an
offline report (`epoch` and `store` absent: git history plays that part).

A parent declares each child in `federation.reportSources`, by exactly one transport:

| Transport | Keys | Reads | Accuracy check |
|---|---|---|---|
| **path** | `path` | A staged file under the manifest's directory | `digest` |
| **git** | `git`, `ref` (default `HEAD`), `path` | The file at the ref. A local repository is read in place; a remote one (`https://…`, `git@…`) through a bare clone under the server's state directory | The new commit must descend from the accepted one |
| **url** | `url`, `token` (name of an environment variable) | `<url>/v1/views/report?partial=true` with the token as a bearer and `If-None-Match` | Epoch and input version |
| **command** | `command` (argv), `env` (variables passed through) | Standard output of the command, run in the manifest's directory | Epoch and input version, if the publication carries them; `digest` |

Common keys: `title`, `audience` (§6), `refresh` and `maxStaleness` (`30s`, `10m`, `2h`, `7d`).
`publisher` pins who must have published the source: an identity such as
`github:github.com/812345601`, optional `attributes` such as `ref`, and `evidence: required` where
a verifying provider is declared ([portal identity](./portal-identity.md)). A publication without
that publisher is refused like a digest mismatch, and the last good one stays.

A command source lets a store Seikika does not know carry publications with no change to Seikika.
In [`examples/dx-federation`](../../examples/dx-federation/README.md), team repositories publish
from GitHub Actions to DX custom tables (Postgres tables in DX's `custom` schema), and the
organization's portal reads them back through a fitting, `seikika-dx read`, from the database
or through a [proxy](./dx-proxy.md) that holds its credential. Each source pins
the repository that must have published it ([portal identity](./portal-identity.md)), and the
tables follow a [schema contract](./schema-contracts.md). Both portals are deployed to GitHub Pages.

Every read is bounded. A publication over 16 MiB is refused before it is read in full; HTTP gives
up after 15s and follows no redirects; a command or git call gets 60s, a cleared environment
(`PATH`, `HOME`, locale, proxy and CA variables, plus the `env` it declares) and no terminal
prompt. Error messages leave out the URL, and `validate` refuses credentials written into one,
so a secret never reaches a report through a source's error.
`seikika validate` checks each source: one transport, a token only with `url`, no `digest` with
`url` (the body changes with every read), durations that parse and are not zero, an audience it
knows, no credentials in a URL (`source.url`), and no token sent over plain HTTP to a host other
than loopback (`source.insecure`). A `token` or a command's `env` may not name the server's own
secrets (`SEIKIKA_*`, `OPENFGA_*`, libpq's `PG…`, `DATABASE_URL`), and a `token` may not name a
credential the server holds for another service (`VAULT_*`, `AWS_*`, `GITHUB_TOKEN`, …): a
source sends its own token, never the server's.

`seikika serve` reads every source on a one-second tick, each on its own interval, at most eight
at a time. `seikika report` reads the sources once, and only the public ones (an offline report
has no viewer to check an audience against, so it neither publishes nor fetches the rest).

A command runs in its own process group. When the read ends, the group is killed, so a process
the command left behind neither outlives the read nor holds its output open.

**Conditional reads cost nothing to build.** The report's ETag hashes what the body is made of:
- the snapshot, store epoch and policy;
- the viewer, their groups and what they may see of each entity;
- the federation status;
- each visible source's entry, with its digest in place of its report;
- the decisions and their rollup, worked out from child reports read in place.

A matching `If-None-Match` is answered 304 before any child report is copied or serialized. A
wide parent (60 children, 9.6 MB) answers it in 1.47 ms at p95 under 16 connections, against
681 ms when the tag was a hash of the body (§9.1).

**Summaries are opt-in.** `?children=summary` returns each child's entry and its `publication`
block without the report (12.7 kB → 3.3 kB for the company). `/v1/views/report/children/{key}`
returns one child in full, under the same audience rule. The nested tree stays the default
because the v1 report contract, the UI and parents of parents read it.

### Shared standards

A fleet portal may start scoring repositories before their teams adopt Seikika. To continue
using one scorecard identity on adoption, declare the shared package under
`federation.standards.<id>` in both portals. Set `title`, `version`, and `scorecards`. Add `kinds`
for other base kinds whose contract belongs to this version. The publisher is an `issuer` by
default and lists team `reportSources` keys under `adopters`. A team sets `role: adopter` and
`authority` to its federal comparison source's key. The source can use any report transport and
must set `maxStaleness`.

The report carries the local version, card membership and a fingerprint of the resolved cards
and base kind definitions. The fingerprint omits source mappings and extensions so teams can
change how they acquire the same facts and add their own fields. The receiving portal's binding
sets the source role. A child can report which contract it used. It has no authority to change
the receiving portal's definitions or evaluated scores.

Use `catalogAliases` to link the same repositories. In the issuer's view, a known adopter's
shared card is represented by the issuer's card when every team row has an explicit alias. The
team's original card and results remain in its publication. A team campaign depending on an
omitted card stays in the original publication, since its summary describes the team's own
evaluation. Team cards remain source-qualified even when they rate the same repository.

An adopter's comparison reads the issuer's current, matching snapshot as a peer cohort. It
excludes the explicitly linked repositories from the peer counts, preserves unavailable evidence,
and leaves the local catalog and rollup unchanged. A version difference, different definitions
at the same version, or an unavailable source prevents the comparison. The cohort needs an
observation time and current source data. An NDJSON job in the Runner connector can supply the
record's `observed_at` timestamp in UTC so `asOf` describes the evidence it scanned. Only links
visible to the current report audience are included. Publish independent upstream and downstream
artifacts and verify publisher identity at the transport boundary.

The [GitLab adoption example](../../examples/gitlab-federal-adoption/README.md) verifies the
baseline, adoption, rollout, catch-up, and later regression in the report UI and scoring engine.
[Shared standards decision](../decisions/D01M9B0BAC7RW41SFP4631CCCC2.md)

## 6. Permissions over the graph

### 6.1 What is built

**The child's ceiling.** A url source's `token` belongs to a principal *in the child*
(`user:division-reader` in payments). The child answers that principal the way it answers anyone:
its own OpenFGA model decides which entities and which facets the principal sees. A service that
payments marks `restricted` is not visible to `division-reader`, so it never enters the
division, not even for the division's admin. Rule details that payments keeps for owners
(`facets: {details: owner}`) reach the division as a level without the rules. Git, path and
command sources have no principal: what the child put in the file is what it published.

**The parent's audience.** The parent decides which of its own viewers see each source:

| `audience` | Who sees the source |
|---|---|
| `public` (or `public: true`) | Everyone, including guests and the offline report |
| `members` | Anyone signed in to the parent |
| `group:<id>` | Members of that group in the parent's own model (`group:<id>#member`) |
| `admins` (default) | The parent's admins |

A group audience is checked against the parent's live authorization data, so removing someone
from `data-leads` in the company's identity provider takes the `data` source out of that
person's view on the next read (0.52s measured). Admins see every source; a guest sees only
public ones, even when the guest token's principal would be an admin.

**Effective visibility** is the intersection: a person in the company sees a fact from payments
only if payments shows it to `division-reader`, the division shows the payments source to the
company's reader, and the company shows the division source to that person.

**Revocation runs both ways.**

| Who revokes | How | Effect at the parent |
|---|---|---|
| The child | Removes the reader's token or tuple | The next read answers 401 or 403; the parent **withdraws** the publication instead of keeping the last good one, and siblings are untouched |
| The parent | Changes its audience or group membership | The next read of the parent's report leaves the source out |

A child that is merely unreachable (network error, timeout, 5xx) does not withdraw anything: the
parent keeps the last publication and says why. Refusal is a decision; an outage is not.

**Reader tokens read the report and nothing else.** A parent's reader token is scoped to
`report:read`, and expires:
- **Stored tokens:** `seikika token create --scope report:read --expires-in 90d`.
- **Static tokens:** `subject=token;scope=report:read;expires=<RFC 3339>` in `SEIKIKA_PATS`.

Such a token authenticates only `GET`/`HEAD` on `/v1/views/report` and
`/v1/views/report/children/{key}`. Anything else, MCP included, is 403 `insufficient-scope`
(RFC 6750 §3.1), and an expired token is 401 `token-expired`.

When the token store cannot be read (Postgres out of reach), the answer is 503
`credentials-unavailable` rather than 401, so a parent keeps the last publication instead of
withdrawing it.

A response to an expiring token names the expiry in `seikika-token-expires`. The parent shows it
as `source.tokenExpires`, with a `warning` from seven days before. Even an unscoped reader is
only a viewer: writes need connector tokens or admin rights.

### 6.2 Options considered

| Option | How it works | Verdict |
|---|---|---|
| **Child ceiling + parent audience** (built) | The child filters for a principal it issues; the parent filters its own viewers per source | Built. Each owner keeps its model, no runtime calls between models, and both sides can revoke on their own |
| Per-audience publications | The child publishes several reports, one per parent audience (public, leads, admins), and the parent picks by viewer | A later refinement of the above: several url sources with different tokens already do it. Worth a convenience only if one child needs many audiences |
| Tuple export up | The child exports its authorization tuples, and the parent evaluates the child's entities with them | Deferred. It shares identities across portals (whose `user:dana` is it?) and makes the parent able to see what the child refused it |
| Delegated check at read time | The parent asks the child "may this person see X?" for each read | Rejected. It is the runtime coupling federation avoids (D68): every parent read depends on every child being up, and the child learns who reads the parent |
| One shared OpenFGA store | All portals write tuples to one store and one model | Rejected for heterogeneous teams. It forces one model and one identity space, and takes the storage choice away from the teams this design is for. A single company that wants it can still run one portal with namespaces |

### 6.3 Identity across layers

A parent's viewer is never forwarded to a child. Identities only meet at the parent's audience,
which uses the parent's own groups. A company that wants "Dana sees payments because Dana is in
payments" says so in the company: a `group:payments-readers` audience fed by the company's
identity provider. The child sees one principal per parent, which makes its audit log say which
parent read what.

## 7. Freshness and accuracy

### 7.1 Freshness

Two clocks, both shown on each source as `source.status`:

| Status | When |
|---|---|
| `fresh` | The data's `asOf` is within `maxStaleness`, and the source was read or confirmed within `maxStaleness` |
| `stale` | Either is older. Old data stays stale even when every read succeeds |
| `unavailable` | Nothing accepted: never read, refused or withdrawn |

A source with no `maxStaleness` is never stale. A 304 confirms the publication without changing
it, so a parent's entry stays byte for byte the same between reads that change nothing.

**The watermark.** A parent's `publication.asOf` is the minimum of its own oldest observation
and its visible children's `asOf`. Because it is computed per viewer, a person who sees fewer
sources can get a newer watermark, and it never leaks the age of a source the viewer can't see.

**Propagation** is the sum of refresh intervals along the path: a change in payments was visible
in payments after 0.57s, in the division after 2.02s and in the company after 2.86s with a 2s
refresh per hop.

**Conditional reads.** A report carries an ETag: the first 16 bytes of a SHA-256 over what the
body is made of, including the caller (§5), so two principals get different ETags. An unchanged
report answers 304 with no body (median 1.1 ms measured). A single child's report
(`/v1/views/report/children/{key}`) carries a hash of its own body.

### 7.2 Accuracy

| Event | Parent's response |
|---|---|
| Lower input version, same epoch | Refused as `rewound: input version …`; the newer publication stays until the child passes it |
| New epoch (a memory restart, a recreated database, a new adapter file) | Accepted as a **reset**: `source.resets` counts them |
| Git commit that doesn't descend from the accepted one | Refused as `rewound: commit … does not descend from …` |
| Bytes that don't match `digest` | Refused, nothing accepted |
| A publisher other than the pinned one, none, or other pinned attributes | Refused; the last accepted publication stays |
| Invalid JSON, missing fields, over 16 MiB | Refused, last good kept |
| Network error, timeout, 5xx, process failure | Last good kept, `source.error` set |
| 401 or 403 | Publication withdrawn |

A restore of the payments schema from a backup is the case that motivated the epoch: the backup
carries the epoch, the version goes back from 6 to 3, and the division keeps version 6 until
payments reaches 7. A schema created anew draws a new epoch, so it is a reset rather than a
rollback.

Each source's entry shows what the parent holds: transport, status, error, `acceptedAt`,
`asOf`, `commit`, `epoch`, `inputVersion`, `snapshot` and `resets`.

## 8. Operations

| Concern | What happens |
|---|---|
| Child down | Parent keeps the last publication, marks the error, recovers on the next good read |
| Parent restart | A served parent restores each source's accepted publication from `<state dir>/served/<portal>/publications/` (one metadata line, then the child's bytes; mode 0600, replaced by an atomic rename). It restores a file only if the digest matches, the source's identity (path, url, token variable, git, ref, command, env) is unchanged and any pinned digest and publisher still hold, so the rewind check survives the restart. Path sources are then read again; the rest on their first tick. A 401 or 403 deletes the file. Measured: a division killed with SIGKILL while payments was down served payments' last publication 0.8 s after restart |
| Many readers of a new snapshot | Each snapshot caches its authorization decisions; with Postgres, only reads fenced to that snapshot and permission generation use them. The first read to miss a decision asks OpenFGA; concurrent reads of the same snapshot wait for that answer rather than asking again. A read that fails or is cancelled hands its tuples on |
| Child's store down | A Postgres-backed child waits at most 2 s for a connection, then answers 503 with `Retry-After: 2`; the parent keeps the last publication with `HTTP 503 snapshot-not-ready` |
| Adapter crash | Restarted on the next call; reads retried, writes not (§4) |
| Command source | Runs in the manifest's directory with a cleared environment: in the 60-child test the probe saw none of the server's variables except the one it declared |
| Remote git | One bare clone per source under the state directory, fetched each refresh |
| Large trees | 60 children of 400 services (9.6 MB of publications) plus a remote git clone and a command source were all accepted 1.7s after start. The composed report is 7.4 MB, served in a median 564 ms, with the server at 397 MB RSS; `?children=summary` serves the entries without the reports |

To run the examples:

```sh
cargo build
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 scripts/federation-storage-acceptance.py --out results.json
```

The script needs PostgreSQL 16 (`initdb` on `PATH` or under `/usr/lib/postgresql/16/bin`), git,
Python 3 and OpenFGA, and uses ports 18081–18085.

## 9. Measured results

All 26 cases pass. The 23 cases of the first build passed five consecutive runs; the table below is from the run after the load fixes (D01M8X0H9P09W6332VHGZZ5RQXN), which added three cases and changed four results. The table lists each with what it measured.

| Layer | Case | Result |
|---|---|---|
| auth | The child's policy is the ceiling | Owner sees 3 services; the division, even its admin, sees 2 |
| auth | Owner-only rule details stay with the owner | The division sees the level without rules |
| auth | The parent decides who sees each source | A member sees 2 sources, a data lead 3, the CTO 4; anonymous 401 |
| auth | A read token can only read | Native write 403, ingest 401, refresh 403 |
| auth | A scoped read token reads the report only, names its expiry, and the parent warns | Report 200; five other reads and MCP 403 `insufficient-scope`; a lapsed token 401 `token-expired`; a stored scoped token the same; the division warns three days ahead |
| auth | A child that revokes the reader takes its data back | `HTTP 401 invalid-credentials`, publication withdrawn, three siblings untouched |
| auth | A group change in the parent takes a source away | Gone from the person's view in 0.53s |
| auth | An offline report carries and reads only public sources | One child; url, group and admin sources neither published nor fetched |
| auth | A token over plain HTTP to another host | `seikika validate`: `source.insecure` |
| freshness | Postgres change reaches division, then company | 0.56s, 2.01s, 2.74s (2s refresh per hop) |
| freshness | A new git commit reaches the company | 2.12s |
| freshness | The company's `asOf` is the oldest below it | Minimum over visible sources; a viewer with fewer sources gets their own minimum |
| freshness | Old data is stale even when the read is fresh | Stale at 2h old with `maxStaleness: 1h`; fresh after the record was observed again |
| operations | Each publication names its store | data `exec`, division `memory`, payments `postgres`, the two files none |
| performance | An unchanged report costs a 304 | 3,638 bytes first, then 304 with no body, median 1.1 ms; ETag differs per principal |
| operations | A child that goes down | Last publication kept with the error; after restart the SQLite store kept its epoch at version 4 |
| accuracy | Force-push back to an older commit | Refused as rewound; the newer report kept |
| accuracy | A memory child restarts | Reset, `resets: 1`, no error |
| operations | A parent killed while its child is down | After SIGKILL and restart, the division served payments' version 3 from one remembered file within 0.8s, with the child's error; recovered with no reset |
| accuracy | A broken object in the bucket | `The report publication is invalid JSON.`; last good kept |
| performance | An oversize publication | Refused at 16 MiB without reading the rest |
| accuracy | Postgres restored in place from a backup | Kept version 6 while the child published 3; accepted 7 |
| operations | Postgres stops under a served child | Payments answered 503 with `Retry-After: 2` after 2.0s (before the fix: no answer within 5s); the division kept the last publication with `HTTP 503 snapshot-not-ready` and recovered after |
| operations | The adapter process is killed | The next ingest landed in the same SQLite file |
| performance | A summary read | Full report 12,701 bytes, summary 3,253 bytes for four children, 304 when unchanged; one child 5,236 bytes with the same digest; a child outside the viewer's audience 404 |
| performance | Sixty large children of every transport | Accepted in 1.7s; 7.4 MB composed report, median 564 ms, RSS 397 MB |

Below the harness, `crates/seikika-store/tests/contract.rs` holds memory, the SQLite adapter and
(with `SEIKIKA_TEST_DATABASE_URL`) Postgres to the same inputs and versions for one write script,
and tests the adapter's restart and retry rules. `crates/seikika-api/src/report/publications/tests.rs`
tests rewinds, resets, staleness, withdrawal, digest pins and audiences without a network.

### 9.1 Under load

`experiments/federation-load/load.py` drives the same company with oha and holds it to ten bars
written before the first run ([results](../../experiments/federation-load/RESULTS.md)).

| Bar | Before the load fixes | After |
|---|---|---|
| B1 `payments` report, p95 | 40.12 ms | 1.91 ms |
| B4 wide parent, conditional read, p95 | 680.57 ms | 1.47 ms |
| B7 `payments` p95 under 100 polling parents | 5,926 ms | 16.87 ms |
| B8 slowest answer while Postgres is down | 15.02 s, client timeouts | 2.03 s, 503 with `Retry-After` |
| B9 first 200 after Postgres returns | 12.53 s | 0.29 s |
| Bars passed | 4 of 10 | 7 of 10 |

The three that fail are published as failed:
- **B5** is relative to B1, which got 21 times faster.
- **B7** counts data older than `maxStaleness` as stale, though every read succeeded.
- **B10** grows with the records its writer adds. With 20 records rewritten instead, no
  server grew.

## 10. Limits and next steps

The [federation threat model](./federation-threat-model.md) rates the risks of this design and records four patched findings (D01M8XKPHC4GD3K6545AZ74WSGT).

The five limits of the first build are closed (D01M8X0H9P09W6332VHGZZ5RQXN): child summaries and
cheap 304s, a 503 within 2 s while Postgres is down, persisted acceptance, scoped and expiring
reader tokens, and process groups for commands.

| Finding | Effect | Next step |
|---|---|---|
| Every hop adds its refresh interval | Propagation through three layers is the sum of three intervals | Short intervals are cheap because of 304s; a push notification from child to parent is possible but would be the first runtime call up |
| Command and git sources trust the bytes | A command can print anything | Pin a `digest` for staged artifacts, and a `publisher` for every source ([portal identity](./portal-identity.md)). A claim is safety, not security: require evidence from a verifying provider where a team needs provenance |
| The first read of a new snapshot checks each entity | One OpenFGA check per entity shown, shared by concurrent readers: 0.3–0.6 s for about 600 services on the test machine | Warm the cache for frequent readers on publication, or check only the entities a page shows |
| Summaries are opt-in | A parent of parents still reads the full nested tree | Make `?children=summary` the default in a v2 report contract |
| A failing authorizer is asked again one reader at a time | When checks fail, the readers waiting on them take turns asking again, so the last of N readers waits about N failures. Failures of the local OpenFGA are usually immediate | Hand the failure to the waiting reads for one round |
| The state directory is trusted | A remembered publication's digest catches damage, not forgery: whoever can write the state directory can plant a publication for an unpinned source | Keep the directory owned by the server's user; pin a `digest` where provenance matters |
| A command's descendant can leave its group | A process that calls `setsid` escapes the group kill | Run command sources in a container or a cgroup where that matters |
| Three load bars fail as written (B5, B7, B10) | The diagnostics show the bars' flaws, not a leak or a regression | Write the next bars with an absolute B5, a writer during B7 and fixed records for B10, before running them |

## Sources

- `crates/seikika-store/src/exec.rs`, `crates/seikika-store/src/lib.rs`,
  `crates/seikika-store/src/pg.rs`: store contract, adapter protocol, epochs.
- `crates/seikika-api/src/report/publications.rs` and `publications/fetch.rs`: sources,
  acceptance, audiences, transports.
- `crates/seikika-api/src/report.rs`: the publication block, watermark and ETag.
- `crates/seikika-model/src/sources.rs`: source validation.
- `examples/federated-storage/`: the six-portal company.
- `scripts/federation-storage-acceptance.py`: the integration cases.
- `examples/dx-federation/`: command sources over DX custom tables, published with GitHub
  Actions and Pages; `examples/dx-federation/acceptance.py` runs it against a Postgres stand-in.
- [federation.md](./federation.md), [federation-inventory.md](./federation-inventory.md),
  [federated-actions.md](./federated-actions.md), [authorization.md](../authorization.md).
- RFC 9110 §8.8.3 and §13.1.2 (ETag, If-None-Match), §10.2.3 (Retry-After),
  https://www.rfc-editor.org/rfc/rfc9110.
- RFC 6750 §3.1 (`insufficient_scope`, `invalid_token`), https://www.rfc-editor.org/rfc/rfc6750.
- OpenFGA v1.22.1 `openfga run --help` (`--request-timeout`, default 3s), read from the binary.
- `experiments/federation-load/`: the load bars, harness and results.
- sqlx `PoolOptions::acquire_timeout` (default 30s), https://docs.rs/sqlx/latest/sqlx/pool/struct.PoolOptions.html
  (secondary: read from the crate's documentation; the 2 s bound Seikika sets is measured in §9).
