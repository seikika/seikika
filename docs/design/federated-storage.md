# Federated Storage: Layers That Keep Their Own Data

*Status: built (D01M8WVY9E7G9NKSNS232FAKY7T). This document is about the box: how Seikika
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
| Did we test it? | `scripts/federation-storage-acceptance.py` builds a six-portal company over Postgres, SQLite through an adapter, memory, a git repository and a bucket, then runs 23 cases on auth, freshness, accuracy, performance and operations. All pass (§9). |

What is left: the parent serves the whole nested tree on every read, which is fine at 60 large
children but grows with them; a Postgres-backed child stops answering reads while its database
is down instead of answering 503; a parent's memory of what it accepted is lost when it restarts;
and read tokens have neither scopes nor expiry (§10).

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

Every read is bounded. A publication over 16 MiB is refused before it is read in full; HTTP gives
up after 15s and follows no redirects; a command or git call gets 60s, a cleared environment
(`PATH`, `HOME`, locale, proxy and CA variables, plus the `env` it declares) and no terminal
prompt. Error messages leave out the URL, and `validate` refuses credentials written into one,
so a secret never reaches a report through a source's error.
`seikika validate` checks each source: one transport, a token only with `url`, no `digest` with
`url` (the body changes with every read), durations that parse and are not zero, an audience it
knows, no credentials in a URL (`source.url`), and no token sent over plain HTTP to a host other
than loopback (`source.insecure`).

`seikika serve` reads every source on a one-second tick, each on its own interval, at most eight
at a time. `seikika report` reads the sources once, and only the public ones (an offline report
has no viewer to check an audience against, so it neither publishes nor fetches the rest).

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

**Reader tokens read.** The reader principal is a viewer in the child. Writes need connector
tokens or admin rights: the measured reader got 404 on native writes and refresh, and 401 on
ingest.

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

**Conditional reads.** A report carries an ETag: the first 16 bytes of the SHA-256 of the body,
which is shaped for the caller, so two principals get different ETags. An unchanged report
answers 304 with no body (median 1.0 ms measured).

### 7.2 Accuracy

| Event | Parent's response |
|---|---|
| Lower input version, same epoch | Refused as `rewound: input version …`; the newer publication stays until the child passes it |
| New epoch (a memory restart, a recreated database, a new adapter file) | Accepted as a **reset**: `source.resets` counts them |
| Git commit that doesn't descend from the accepted one | Refused as `rewound: commit … does not descend from …` |
| Bytes that don't match `digest` | Refused, nothing accepted |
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
| Parent restart | Path sources are read at start; the rest on their first tick. What the parent accepted before is forgotten, so the first read after a restart is accepted without the rewind check (§10) |
| Adapter crash | Restarted on the next call; reads retried, writes not (§4) |
| Command source | Runs in the manifest's directory with a cleared environment: in the 60-child test the probe saw none of the server's variables except the one it declared |
| Remote git | One bare clone per source under the state directory, fetched each refresh |
| Large trees | 60 children of 400 services (9.6 MB of publications) plus a remote git clone and a command source were all accepted 1.9s after start. The composed report is 7.4 MB, served in a median 660 ms, with the server at 374 MB RSS |

To run the examples:

```sh
cargo build
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 scripts/federation-storage-acceptance.py --out results.json
```

The script needs PostgreSQL 16 (`initdb` on `PATH` or under `/usr/lib/postgresql/16/bin`), git,
Python 3 and OpenFGA, and uses ports 18081–18085.

## 9. Measured results

All 23 cases pass (five consecutive runs, the last two after the review fixes; timings below are from one run, and the 60-child median ranged 660–740 ms across them). The table lists each with what it measured.

| Layer | Case | Result |
|---|---|---|
| auth | The child's policy is the ceiling | Owner sees 3 services; the division, even its admin, sees 2 |
| auth | Owner-only rule details stay with the owner | The division sees the level without rules |
| auth | The parent decides who sees each source | A member sees 2 sources, a data lead 3, the CTO 4; anonymous 401 |
| auth | A read token can only read | Native write 404, ingest 401, refresh 404 |
| auth | A child that revokes the reader takes its data back | `HTTP 401 invalid-credentials`, publication withdrawn, three siblings untouched |
| auth | A group change in the parent takes a source away | Gone from the person's view in 0.52s |
| auth | An offline report carries and reads only public sources | One child; url, group and admin sources neither published nor fetched |
| auth | A token over plain HTTP to another host | `seikika validate`: `source.insecure` |
| freshness | Postgres change reaches division, then company | 0.57s, 2.02s, 2.86s (2s refresh per hop) |
| freshness | A new git commit reaches the company | 2.10s |
| freshness | The company's `asOf` is the oldest below it | Minimum over visible sources; a viewer with fewer sources gets their own minimum |
| freshness | Old data is stale even when the read is fresh | Stale at 2h old with `maxStaleness: 1h`; fresh after the record was observed again |
| operations | Each publication names its store | data `exec`, division `memory`, payments `postgres`, the two files none |
| performance | An unchanged report costs a 304 | 3,447 bytes first, then 304 with no body, median 1.0 ms; ETag differs per principal |
| operations | A child that goes down | Last publication kept with the error; after restart the SQLite store kept its epoch at version 4 |
| accuracy | Force-push back to an older commit | Refused as rewound; the newer report kept |
| accuracy | A memory child restarts | Reset, `resets: 1`, no error |
| accuracy | A broken object in the bucket | `The report publication is invalid JSON.`; last good kept |
| performance | An oversize publication | Refused at 16 MiB without reading the rest |
| accuracy | Postgres restored in place from a backup | Kept version 6 while the child published 3; accepted 7 |
| operations | Postgres stops under a served child | The child gave no answer within 5s; the division kept the last publication and recovered after |
| operations | The adapter process is killed | The next ingest landed in the same SQLite file |
| performance | Sixty large children of every transport | Accepted in 1.9s; 7.4 MB composed report, median 660 ms, RSS 374 MB |

Below the harness, `crates/seikika-store/tests/contract.rs` holds memory, the SQLite adapter and
(with `SEIKIKA_TEST_DATABASE_URL`) Postgres to the same inputs and versions for one write script,
and tests the adapter's restart and retry rules. `crates/seikika-api/src/report/publications/tests.rs`
tests rewinds, resets, staleness, withdrawal, digest pins and audiences without a network.

## 10. Limits and next steps

| Finding | Effect | Next step |
|---|---|---|
| A parent serves the whole nested tree on every read | Cost grows with the sum of children: 660 ms and 7.4 MB at 60 children of 400 services | Serve child summaries by default and the full report per child on request; parents of parents then read summaries |
| A Postgres-backed child hangs reads while Postgres is down | Every read waits for a pool connection (sqlx's 30s default) before failing; a parent's read times out at 15s instead of getting a 503 | Set a short pool acquire timeout for reads and answer 503 with `Retry-After` |
| A parent forgets what it accepted when it restarts | The first read after a restart is accepted without the rewind check | Persist each source's accepted epoch, version and commit under the state directory |
| Read tokens have no scope or expiry | A leaked reader token reads until the child removes it | Scoped, expiring tokens for parent readers (a `report:read` scope) |
| Every hop adds its refresh interval | Propagation through three layers is the sum of three intervals | Short intervals are cheap because of 304s; a push notification from child to parent is possible but would be the first runtime call up |
| Command and git sources trust the bytes | A command can print anything | Pin a `digest` for staged artifacts; sign publications if a team needs provenance |
| A command's descendants are not killed | A process the command leaves in the background outlives the read (Seikika stops waiting on its output after the read's deadline) | Run each command in its own process group and kill the group |

## Sources

- `crates/seikika-store/src/exec.rs`, `crates/seikika-store/src/lib.rs`,
  `crates/seikika-store/src/pg.rs`: store contract, adapter protocol, epochs.
- `crates/seikika-api/src/report/publications.rs` and `publications/fetch.rs`: sources,
  acceptance, audiences, transports.
- `crates/seikika-api/src/report.rs`: the publication block, watermark and ETag.
- `crates/seikika-model/src/sources.rs`: source validation.
- `examples/federated-storage/`: the six-portal company.
- `scripts/federation-storage-acceptance.py`: the integration cases.
- [federation.md](./federation.md), [federation-inventory.md](./federation-inventory.md),
  [federated-actions.md](./federated-actions.md), [authorization.md](../authorization.md).
- RFC 9110 §8.8.3 and §13.1.2 (ETag, If-None-Match), https://www.rfc-editor.org/rfc/rfc9110.
- sqlx `PoolOptions::acquire_timeout` (default 30s), https://docs.rs/sqlx/latest/sqlx/pool/struct.PoolOptions.html
  (secondary: read from the crate's documentation, not measured beyond the 5s probe).
