# Connector Control: Telling Connectors What to Refresh

*Status: design, 2026-11-20 (decision D48). Amends D42: ingestion stays an OpenAPI endpoint and is
still not a governed standard, but Seikika now also owns a **control channel** to connectors. Works
with [action-runs.md](./action-runs.md), which uses scoped refreshes to verify action outcomes.*

> **Implementation status (M4 done):** the hub (queues, coalescing, priorities, deadlines,
> `ack`/`complete`), the stdio supervisor for in-image connectors, long-poll for remote ones, initial
> resync on register, the freshness loop, resync reconciliation with a deletion threshold, and
> entity refresh routed by the records that produced the entity are built, with the GitHub, git-files
> and SCIM connectors and a conformance kit (`seikika connector test`). Since
> [D01M92P2NP204DRQPD2PE2CYG6E](../decisions/D01M92P2NP204DRQPD2PE2CYG6E.md) the rules run without
> I/O in `crates/seikika-connect-core` (this doc is about the box): redelivery, `max_concurrency`,
> rate-limit holds, cancel on timeout, `since` cursors, quarantine and scan protection are built,
> and the [connector sandbox](https://seikika.com/connector-sandbox/) runs the same code in the
> browser. Since [D01M939Q54YMW25S35NCQ97VXP5](../decisions/D01M939Q54YMW25S35NCQ97VXP5.md) the hub
> answers `register` with `welcome`, and connectors use the features it lists: `open`,
> `connector_state`, `retry`, `progress` and `batch_sequence`. Since
> [D01M93WWPNRQ4ZACJ7HX61CPY54](../decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md) a connector can also
> carry out actions: `preview` and `run` are commands on its session (§4). Since
> [D01MAP5TP17954JK72MGCES2FCJ](../decisions/D01MAP5TP17954JK72MGCES2FCJ.md) several instances
> share connector control through Postgres, and one of them leads (§9). **Not yet:** the
> simulated connector for `seikika dev`. Details: [v1-spec.md](../v1-spec.md) §9 (M4 notes).

---

## 1. Conclusion

Seikika needs to **ask** connectors for data, not only receive it. The connector API therefore has two
halves:

| Half | Direction | Purpose |
|---|---|---|
| **Ingest** (unchanged, D42) | Connector → Seikika | `POST /v1/ingest`: raw records, fragments, relations, deletes, snapshot markers |
| **Control** (new) | Seikika → connector | Registration and capabilities, **commands** (scoped refresh, resync, cancel), acknowledgements and completion |

The point of control is **closing loops**: a user clicks "refresh" on an entity page, an agent needs
current data before answering, or an action has to prove its effect happened (§5). Each of those needs a
refresh of *specific* records, and a way to know **when the fresh data is visible**.

## 2. Requirements

1. **Scoped refresh:** by external ids, by kind plus selector, or "changed since" a cursor, not only a
   full resync.
2. **Completion you can wait on:** a command ends in a terminal status, and Seikika can tell the
   requester which snapshot contains the result (read-your-writes).
3. **Works in the single-container deployment (G1):** in-image connectors need no network setup, and
   remote connectors need no inbound ports.
4. **Bounded:** commands coalesce, respect connector concurrency and rate limits, and time out
   visibly. With Postgres they outlive the instance that queued them (§9, D01MAP5TP17954JK72MGCES2FCJ).
   Without it, a portal restart ends them, and connectors resync on registration.
5. **Safe:** a scoped refresh removes data only with an explicit `delete`. A `not_found`
   resolves the lookup and preserves any stored record.
6. **Replaceable (G3):** the control messages are transport-independent, so a connector can move from
   in-image to remote without changing code.

## 3. Transports

| Connector runs… | Commands arrive by | Why |
|---|---|---|
| **In the Seikika image** (child process, D40) | NDJSON on **stdin**; results on stdout | No network, no credentials; same model as MCP stdio servers |
| **Remotely, long-running** (default) | **Long-poll / SSE pull**: `GET /v1/connectors/{id}/commands?wait=30s` | No inbound ports or public endpoint on the connector; works behind NAT, on Cloud Run, Kubernetes or a laptop. The connector authenticates to Seikika with a per-connector token, so credentials flow one way |
| **Remotely, serving HTTP** (optional) | Seikika POSTs to the connector's `/control` endpoint | For connectors that already expose an endpoint and want push latency |
| **On a schedule or in CI** (`once` mode) | On start, the connector drains its pending commands, runs them, reports completion, and exits | Cron, GitHub Actions or Cloud Run jobs; Seikika can trigger such a run (e.g. `workflow_dispatch`) when a command is waiting |

For an in-image executable, write a path such as `./connector` or `../bin/connector` in `package`.
Seikika resolves relative paths from the directory of the YAML or JSON file that declares the
connector, including a file supplied by `include` or a package. A bare command name uses `PATH`.

An in-image connector does not inherit the server's environment. It gets the process basics
(`PATH`, `HOME`, locale, proxies, CA bundles, `RUST_LOG`, `GITHUB_API_URL`) and
`SEIKIKA_CONNECTOR_CONFIG`, never `DATABASE_URL`, PATs or `SEIKIKA_SECRET_*`. Its own credentials
reach it through its config (`token: ${env:GITHUB_TOKEN}`, `${secret:…}`).

Credentials flow one way. No message carries a credential or connector config, and the portal never
writes a secret: a connector that rotates a credential stores it itself, an in-image one through an
opt-in token store that writes to a secret manager
([D01M93GXHGQVMN7Q3B32YEERTHZ](../decisions/D01M93GXHGQVMN7Q3B32YEERTHZ.md),
[secret-vault.md §7](./secret-vault.md#7-rotating-credentials)).

It still runs as the server's user, and a same-user process can read `/proc/<pid>/environ` of any
dumpable process. So on Linux `seikika serve` makes itself non-dumpable at start-up, and the
OpenFGA co-process gets the same kind of allowlist plus its datastore URI in a
`config.yaml`, not in its argv (`/proc/<pid>/cmdline` is readable by every local user). On Linux,
when the server can create and reopen an anonymous file in memory, that entry points at
OpenFGA's standard input. If either step fails, or on other systems, the server writes a private
temporary file (`0600` on Unix) and deletes it once OpenFGA is up. The configuration also gives
each OpenFGA process a preshared key of its own, so a local process that finds its loopback port
cannot read or rewrite the authorization model. Before the server sends that key it asks for proof
that it reached OpenFGA: 32 random keys, of which only the configuration says which 16 are
accepted. An answer counts only while the process still runs. OpenFGA gets no temporary directory, so
its HTTP side reaches its gRPC side through the port it holds, not through a socket file.
That leaves OpenFGA's memory, which holds both: the server cannot make another program non-dumpable, and
whether a same-user process may read it is the host's Yama setting, which an image cannot
choose. Seikika's image can do something else: there the server's user may run OpenFGA but not
read its program (mode `0711`), and Linux makes such a process non-dumpable. For other
installations each in-image connector starts in its own Landlock domain
(`crates/seikika-api/src/confine.rs`): a process in one cannot ptrace, or open `/proc/<pid>/mem`
or `environ` of, any process outside it, OpenFGA and other connectors included. From Linux 6.12 it
cannot signal one either. Its network is unchanged. On a host without Landlock, `SEIKIKA_CONNECTOR_CONFINEMENT` decides
(D01M88668MR8K559A1NYSNQQTX0). `best-effort`, the default, starts the connector unconfined and
says so: the server logs a warning, `/readyz` counts the connectors that started unconfined, and
`/v1/connectors` names them. A field's explain includes `sourceConfinement` when an in-image
connector supplied it, and `seikika doctor` says whether the host it runs on would confine them.
`required` refuses to start an unconfined connector. `serve` also warns when the database URL arrives on `--database-url`, since argv
is readable by every local user.

On a shared server the same domain keeps the server's files from the connector
(`confine/files.rs`, D01MAVCMZV9QFG9XKZ88JNXP4YN), from Linux 6.2:

| Files | Connector |
|---|---|
| State directory, files that give the server access to a secret store | Neither reads nor writes |
| Portal, package cache, connectors directory, directories on `PATH`, Git and SSH settings of the user | Reads |
| Its own temporary directory (`TMPDIR`), what its configuration names inside the state directory, a directory of the portal that its configuration names | Reads and writes |
| Everything else | As the server's user |

A rule covers a directory with all it holds, so nothing can be added directly to a directory above a
protected one. `SEIKIKA_CONNECTOR_FILES=open` gives connectors every file, as in `dev` mode, and
`protected` applies the rules in `dev` mode too. A connector that must not reach the database at all
runs remotely, holding only its own token.

## 4. Messages

All messages are JSON, versioned with the connector API (`v1`), and identical across transports.

**Registration and heartbeat** (connector → Seikika):

```json
{ "type": "register", "protocol": "v1", "connector": "github", "version": "1.4.0", "instance": "github-7f3c",
  "capabilities": {
    "refresh": { "repository": ["external_ids", "since"], "installation": ["external_ids"] },
    "resync": ["repository", "installation", "team"],
    "max_concurrency": 4,
    "rate_limit": { "remaining": 4800, "resets_at": "2026-11-20T10:00:00Z" } } }
```

Capabilities are recorded in the meta catalog ([meta-catalog.md](./meta-catalog.md)), so `seikika plan`
can warn when an action's verification needs a refresh scope that its connector doesn't offer. An
[Ocean compatibility runner](../ocean.md) declares `resync` per kind only, because Ocean integrations
expose `on_resync(kind)` but no scoped refresh.

**Commands** (Seikika → connector):

| Command | Fields | Meaning |
|---|---|---|
| `refresh` | `command_id`, `kind`, one of `external_ids[]` / `selector` / `since`, `reason`, `priority`, `deadline` | Re-read exactly this scope and ingest it |
| `resync` | `command_id`, `kinds[]` | Full read with snapshot markers; the only command that can cause implicit deletes (with the existing safety valves) |
| `cancel` | `command_id`, `target` | Stop a running command, or a run that carries on |
| `preview` | `command_id`, `action`, `action_version`, `entity`, `inputs`, `identity`, `related`, `deadline` | Say what the action would do; read-only (`actions`) |
| `run` | the `preview` fields, `run_id`, `confirmed_effects`, `plan` | Do it (`actions`) |
| `read` | `command_id`, `kind`, one id in `external_ids[]`, `read`, `inputs`, `deadline` | Answer a question about one record in `complete.outputs`; nothing is stored (§10) |

**Results** (connector → Seikika):

- `ack {command_id}` when the connector accepts the command.
- Ingest batches carry the `command_id`, so Seikika knows which records answer which command.
- For each requested external id: a record, an explicit `DELETE`, or `not_found`. Only explicit
  deletes change existence during a scoped refresh. A `not_found` accounts for its id. Requested
  ids that receive no answer are reported as `unresolved`, and turn `succeeded` into
  `partial`, or into `failed` when none was answered.
- A record's `observed_at` (RFC 3339) says when the connector read the source. It stays out of
  `data`, so an unchanged source refreshes to identical data; mappings read it as `observedAt`
  (D01M8VRYSQN2FXT38V61ZXJZSGP).
- `complete {command_id, status: succeeded | partial | failed, counts, errors}`. An error may carry
  `retryable: true` and `retry_after` seconds (`retry`).

**Negotiation** (D01M939Q54YMW25S35NCQ97VXP5). Right after it accepts `register`, Seikika sends
`welcome`. On stdio it is the next line; over HTTP it is in the response to the batch that carried
`register`:

```json
{ "type": "welcome", "protocol": "v1", "seikika": "0.5.0",
  "features": ["open", "connector_state", "retry", "progress", "batch_sequence"],
  "state": "wal:0/16B3748" }
```

`"new": true` says that the portal has never held a record of this connector, as far as it can
tell. It holds none now, and it keeps its records in Postgres or runs in `dev`. A shared portal
without Postgres starts empty each time, so it never says so. The git-files connector then uses
what it can read while a file of another repository is broken. Without `new` and without a kept
`state`, it cannot know whom an entity belonged to, so a new claim waits until that file is
repaired.

A connector uses a feature's messages only after `welcome` lists the feature, and ignores message
types, fields and features it does not know. Until it gets a `welcome`, a connector sends only
what the v0.5.0 release accepts, which closes every message to unknown keys: no `protocol` in
`register` (the SDKs leave it out) and no `command_id` on `state`. Unknown `capabilities` keys are
ignored with a warning, never refused, by hosts newer than v0.5.0.

| Feature | Message or field | Meaning |
|---|---|---|
| `open` | `open {command_id, command, kind \| kinds, external_ids?, since?, deadline?}` | The connector starts a command itself (a subscription event, a CDC batch, a webhook, a changed file) and sends its results like any other. In the Rust SDK a source implements `Source::changed` for a full read, on stdio and over HTTP. It picks the id: `cmd_` and letters or digits, with at least one letter. The command takes no concurrency slot, is never delivered again, fails `disconnected` if its session ends, and is cancelled at its deadline (at most 24 h) |
| `connector_state` | `state {cursor}` without `kind` | One cursor for the whole source (a WAL position, an Airbyte `GLOBAL` state). Kept when its command succeeds, fully or partly, or at once outside a command; returned in `welcome.state`, or in `welcome.previous_state` after the connector's definition changed (D01MAV1A5M723MZV7TT1DCC5ERW) |
| `retry` | `complete.errors[].retryable`, `retry_after` | A failed command whose every error is retryable is queued again after the wait, up to three attempts and within its deadline. Its scan keeps the ids already reported; its cursors are dropped |
| `progress` | `progress {command_id, done, total?, unit?, message?}` | Acknowledges the command and shows on it until it ends |
| `actions` | `capabilities.actions`, the `preview` and `run` commands, `ack.external`, and `effects`, `warnings`, `blockers`, `plan`, `outputs`, `tracks` on `complete` | The connector carries out the actions it lists (D01M93WWPNRQ4ZACJ7HX61CPY54, below) |
| `batch_sequence` | HTTP headers `Seikika-Instance`, `Seikika-Batch` (from 1) | Each numbered batch applies once and in order: a repeat gets 200 `duplicate` (with `welcome` again for a registration), a gap 409 with `seikika-batch-expected`, a concurrent resend 503. A new instance starts at 1 |

`capabilities.durations {resync, refresh}` (seconds) sets the deadline of work Seikika starts on
its own: the initial resync, freshness refreshes and opened commands. The default is 600 s.

**Actions** (`actions`, D01M93WWPNRQ4ZACJ7HX61CPY54). The tool that reads a system also changes it,
on the same session, so its credentials, concurrency and rate-limit budget are declared once:

```json
{ "type": "register", "connector": "github", "version": "1.4.0", "instance": "github-7f3c",
  "capabilities": { "refresh": { "installation": ["external_ids", "selector"] },
    "actions": { "install-approved-app": { "preview": true, "cancel": true } } } }
```

- `preview` must not change anything and reports no records (a record in reply is quarantined). It
  completes with `effects`, `warnings`, `blockers` and an optional opaque `plan`, which comes back
  unchanged in the `run`.
- `run` reports the records it changed. It is delivered once unless the action is annotated
  `idempotent`, because its effect is unknown after a lost session. A run that carries on completes
  with `tracks {kind, externalId}`, a record Seikika refreshes until its `data.state` ends, and may
  say where in `ack.external {id, url}`.
- `identity` is `{mode, principal}`. No credential travels.
- [action-runs.md](./action-runs.md) §5 has the run lifecycle; the full conversation of the reference
  portal is [`protocol/install-approved-app.ndjson`](../../examples/reference-portal/protocol/install-approved-app.ndjson).

## 5. Semantics

- **Delivery:** one instance delivers commands and stores each change in Postgres first (§9). Delivery is
  at-least-once; commands are idempotent by `command_id`. Work delivered to a session that ends, to a
  remote connector that registers as a new instance, or to a remote connector that does not
  acknowledge it within 30 s, is delivered again with the same id and an `attempt` number, up to
  three deliveries, then fails `disconnected`. A supervised process is never redelivered to while it
  lives: it reads its pipe in order, and the deadline watchdog ends a session that hangs. A remote
  connector's timed-out command frees its slot five seconds after the deadline, whether or not the
  connector answers the `cancel`. A redelivered resync keeps the ids earlier deliveries reported.
- **Coalescing:** a queued command whose scope covers a new request absorbs it; both requesters wait
  on the same completion. The command takes the higher priority and keeps its deadline. A command
  already delivered never absorbs a request: it may have read the source before it.
- **Priority:** `interactive` (a person or agent waiting) > `verification` (an action run, see
  [action-runs.md](./action-runs.md)) > `freshness` (scheduled) > `background`.
- **Backpressure:** Seikika never has more than the connector's declared `max_concurrency` (default
  1) delivered and unfinished, and while the declared rate limit is spent (`remaining` 0 before
  `resets_at`, from `register` or a later `complete`) it delivers only interactive commands.
- **Deadlines:** a command past its deadline becomes `timed_out`, and its requesters see that state.
  A connector that stops at the deadline itself completes `cancelled` with code `deadline_exceeded`,
  which Seikika also records as `timed_out`.
  If it was delivered, the connector gets `cancel`; a supervised process that still owes the result
  five seconds later is restarted. Nothing waits forever.
- **Validation:** an invalid result of a known command is quarantined (dropped, reported on the
  command as `invalid_message`, which then finishes `partial` at best); anything else invalid
  rejects its batch. A resync never deletes records another command wrote while it ran, and holds
  its deletes when they reach 90% of a kind or a quarantined message hid an id. An administrator
  accepts a large removal by its size (`seikika connector resync`, or
  `POST /v1/connectors/{name}/resync` with `accept_removals`): the kind is read again, and
  what is missing then goes if it is no more than that number. A damaged read is held whatever
  they accept.
- **Read-your-writes:** after `complete`, the next recompute includes the results. `GET
  /v1/commands/{id}?wait=…` returns the terminal status and the **snapshot id** that contains the
  results, so API, MCP, CLI and UI can show fresh data deterministically.
- **Freshness policies replace connector-side cron.** A kind can declare `maxStaleness` in the
  manifest, and Seikika issues `refresh … since` the connector's last `state` cursor to meet it, or
  a resync when the connector offers no `since` scope or has reported no cursor. Schedules then live
  in reviewed config, not inside each connector.

## 6. Who requests refreshes

| Requester | Interface | Experience |
|---|---|---|
| A person on an entity page | UI "Refresh" | Inline progress, then the page re-renders at the new snapshot with an "as of" time |
| An agent | MCP `refresh_entity` (an MCP task when it runs long) | Returns once fresh data is visible, or a status if it times out |
| An action run | Its verification step | See [action-runs.md](./action-runs.md) §4 |
| Freshness policy | Manifest `maxStaleness` | Background `since` refreshes |
| Operators | CLI `seikika connector refresh|resync`, ops MCP | Same commands, with audit |

**Authorization:** requesting a refresh needs a `can_refresh` permission on the entity in the OpenFGA
model, plus per-principal rate limits. Connectors authenticate with tokens scoped to the kinds they
serve. Every command is audited with its requester.

## 7. Prior art

| System | Mechanism | Lesson |
|---|---|---|
| **Backstage** | `POST /refresh {entityRef}` schedules reprocessing of an entity [P: `plugins/catalog-backend/src/service/createRouter.ts` at `184acad`] | Entity-level refresh is expected. The handler returns once the refresh is scheduled, without saying when fresh data is visible [I, from the handler], which is the gap §5 closes |
| **Flux** | `reconcile.fluxcd.io/requestedAt` annotation asks a controller to reconcile now [S] | A request token, plus the controller recording which request it last handled, lets callers know when their request was served |
| **Argo CD** | `argocd.argoproj.io/refresh` annotation (normal or hard) [S] | Two refresh depths: from cache vs. re-reading the source |
| **Port Ocean** | Per-kind `on_resync` and per-integration resync [P, [ocean.md](../ocean.md)] | Full resyncs only; no scoped refresh to wait on |

## 8. Testing (G2)

- The connector conformance kit (`seikika connector test`, `seikika_connect_core::conformance::Kit`)
  checks registration, resync, scoped refresh, `not_found` vs. missing, idempotence, a redelivered
  id, a command past its deadline, cancel of a running command, and survival of an unknown cancel
  and a malformed command line, and that a connector ignores what a newer portal adds: its first
  exchange carries a `welcome` with an unknown feature, an unknown message type and an unknown
  command field (check 8). The docs site's connector workbench runs the same kit, compiled to
  WebAssembly (`crates/seikika-connect-wasm`), against JavaScript connectors in a Web Worker. Nine
  cards in `extensions/connectors/sandbox` must fail exactly the checks `cards.json` lists, both
  through `seikika connector test` and through the browser engine; CI runs both.
- Probes in `crates/seikika-connect-core/tests/probes/` play the messages of connectors Seikika
  does not ship against the hub: an MCP bridge (pages, `-32002` misses, subscriptions as `open`),
  HTTP with `batch_sequence` (lost responses, reordering, restarts), a Postgres reader (a 50,000-row
  snapshot, watermark lookback, a replication LSN as connector state, `40001` retries, deadlines),
  and Singer and Airbyte adapters. `compat.rs` checks a frozen corpus of v0.5.0 messages against
  v0.5.0's schema and this portal's, and that a connector from a later release still registers.
  The Rust SDK checks everything it writes before a `welcome` against v0.5.0's schema.
- `seikika_connect_core::sim` runs Seikika's rules and a hand-rolled sync against one seeded,
  faulty upstream (latency tails, crashes, malformed records, 503s, empty pages, stalls, herds) and
  asserts six invariants: no catalog collapse, no malformed id stored, every request ends, none
  waits 15 s, no delivered work lost to a crash, never more in flight than declared. Crash between
  `ack` and `complete` is one of its faults. Seed 1 of each profile replays to a hash pinned in
  `sim.rs`, natively and in the browser engine (the fault lab), so both run the same rules.
- The site's protocol tour plays eight chapters (delivery, quarantine, redelivery, held deletes,
  deadlines, containment, conformance, faults at scale) at build time and fails the build when a
  chapter's claim stops holding.
- A simulated connector in `seikika dev` and preview environments answers commands from fixtures, so
  refresh and action-verification flows run in tests without real SaaS calls.

## 9. Several instances

Status: built (D01MAP5TP17954JK72MGCES2FCJ). This section is about the box: it changes who runs the hub, and
nothing in the protocol. A portal without Postgres runs as one instance and keeps the hub in memory.

**One instance leads.** It holds the lease in `connector_control`, runs the in-image connectors and the
freshness loop, and delivers every command. Each other instance reads the stored state into a hub of
its own, which answers `GET /v1/connectors` and `GET /v1/commands/{id}`. It passes the rest to the
leader.

| Table | Contents |
|---|---|
| `connector_control` | One row per portal: holder, term, expiry, state format, revision |
| `connector_state` | One document per connector: registration, queue, deliveries, cursors, last reads, failed reads |
| `connector_commands` | One document per command. Finished commands are kept for 24 hours |
| `connector_calls` | Requests from other instances to the leader, with the leader's reply |

**The lease.** It lasts 10 s by the database's clock. The leader renews it every 3 s and stops its
connectors 2 s before it would end. An instance may take a free lease when two conditions hold.

- Its policy is the published one. An upgrade that changes the policy moves connector control to the
  new release, and one that does not lets either release lead.
- It can read the stored state. `STATE_FORMAT` in `hub/shared.rs` rises when an older release would
  misread it.

**The fence.** Each lease has a term one higher than the last. Ingest and state changes lock the lease
row and check the term in the transaction that makes the change. A claim waits for changes already
begun, so a new leader reads everything its predecessor stored, and the predecessor's next change
fails with a conflict. It then drops its hub and follows.

**Order.** The leader stores a command as delivered before it writes it to a connector. A crash between
the two loses a delivery, which is safe: a read is delivered again, and a run fails with its effect
unknown. The leader also checks that a run's action is still open before it delivers the run, because
the instance that asked for it may have died and the action may have failed since.

**Takeover.** The new leader loads the state and settles what its predecessor left.

| Work | What happens |
|---|---|
| Queued | Kept |
| Delivered read, in-image connector | Queued again, up to three deliveries |
| Delivered run, in-image connector | Failed with its effect unknown, or queued again when the action is idempotent |
| Work a remote connector holds | Kept. The connector reports it to whichever instance it reaches |
| A scan in progress | Records stored since the scan's first delivery count as seen. If that version is unknown, its deletes are held |
| Kinds with a freshness policy | Read again when the policy says so |
| Kinds without one | Read again once, because nothing else would notice what changed in between |
| Kinds of a connector whose definition changed | Cursors dropped and every kind read again |

**Calls.** An instance that is not the leader inserts a row and waits up to 20 s. The leader applies
the request and writes the reply in one transaction. A caller that gives up deletes its row. The
delete succeeds only if there is no reply, so the caller knows that nothing happened.

**Stopping.** On SIGTERM an instance answers `/readyz` with 503 and refuses new runs and approvals
with 503 `stopping`, which leaves the confirmation token unspent. It delivers nothing more, waits up
to `SEIKIKA_SHUTDOWN_GRACE_SECONDS` (8 by default) for runs in progress, and releases the lease.

**A connector that ends.** An in-image connector is started again when its process ends. The kinds
without a freshness policy are then read once more, as after a takeover. So are those of a remote
connector that registers as another instance. Two copies that start together may cause two reads.

**Failed reads.** A full read that fails is tried again after 10 s, with waits that double up to 10
minutes, with or without a freshness policy
([#837](https://github.com/seikika/seikika/issues/837)). `GET /v1/connectors` lists failed reads with
their error.

**What Postgres cannot store.** The portal replaces NUL characters in a connector's message with U+FFFD
before it uses the message, and logs a warning. It quarantines a record whose id is longer than 2,000
bytes. When Postgres refuses the stored state all the same, the leader gives up its lease and goes on
from what is stored, so one connector's state cannot hold up the others'.

**The first read.** `/readyz` answers 200 once the portal has a snapshot, which on a new database is an empty one.
`connectors.reading` in its body counts the in-image connectors whose first read of entities is not in that snapshot
yet. A failed read counts as done. `seikika serve --detach` waits up to 15 s for zero, because until then
a valid token gets `identity-unmapped`. Connectors that only add check results are not waited for.

**Requests during a change.** A request on an action is prepared on one snapshot and admitted only if
that snapshot is still the published one. If not, it is prepared again on the new one, up to eight
times, before anything is saved. A run that needs no approval, or an approval, whose connector has not
registered with the new leader answers 503 `connector-unavailable` and is not recorded. A preview made in that moment lists no
effects, so once the connector is back its token answers 409 `preview-stale`.

**Checks.** `hub/shared.rs` and `hub/reads.rs` have unit tests for takeover, scans and retries.
`crates/seikika-store/tests/control_pg.rs` tests the lease, the fence and calls on Postgres.
`scripts/connector-ha-acceptance.py` runs three instances and kills, freezes and replaces them, also
while people request and approve actions. `crates/seikika-api/tests/actions_republish.rs` publishes and
restarts in the middle of a request.

## 10. Live reads

Status: built (D01MAQJ18FJ068B95VXAW1ER76V). About the box. Some answers must be fresh and must not be
kept, such as a container's log. A connector lists them per record kind in `capabilities.reads`, for
example `{"kubernetes-workload": ["activity", "logs"]}`, and gets a `read` for one record.

**The read goes to a process of its own.** The portal starts the connector for that one command, with
the same config and confinement as its session, and stops it after `complete`. Three things follow.

- **Nothing is stored.** The answer never reaches the hub, whose state is in Postgres on a portal with
  several instances, or the ingest path.
- **Nobody waits for a scan.** A session runs one command at a time by default.
- **Every instance answers its own readers.** The lease in §9 plays no part.

| Limit | Value |
|---|---|
| Processes at once, per instance | 8, of which one reader uses at most 4. A reader waits up to 5 s for each of the two turns, then gets 503 |
| Time to answer | 15 s, and 3 s more before the process is killed |
| Answer | One frame, 8 MiB |

A reader who goes away stops the process. A `not_found` without `outputs` means the source no longer has
the record. A message that breaks the schema ends the read, and the portal's log says where, without
quoting the message. The hub never sends `read`, so a remote connector cannot be asked yet.

The API that asks must check permission itself: the protocol does not know who reads.
`crates/seikika-serve/tests/workloads.rs` runs a connector that exits, refuses and breaks the schema.

## 11. A connector's memory

Status: built ([D01MATYYW1A7YJRTFMZZMD6BPJF](../decisions/D01MATYYW1A7YJRTFMZZMD6BPJF.md)). About the box. A source
that only sends changes, such as an identity provider, does not repeat them after its connector restarts.

**It is stored with the records.** `connector-memory` records go through `POST /v1/ingest` in the same
batch as catalog records, so both change or neither does. `Store::snapshot` leaves them out.

**A batch can depend on what the connector read.** Every write holds the store's one writer lock, so
comparing `if_version` there is enough. A 409 `record-changed` says that something was stored in
between. A request that was given up on and arrives late is refused the same way.

**The epoch tells a reset from a rollback.** The read returns the store's epoch and version. With
another epoch, or a version that went back, the connector drops what it knows and reads everything.
An empty store gets everything from the connector again.

**Checks.** `crates/seikika-store/tests/contract.rs` holds memory and Postgres to one script.
`scripts/scim-acceptance.py` uses it under failures.

## Sources

- Backstage catalog router and API docs: `plugins/catalog-backend/src/service/createRouter.ts`,
  `docs/features/software-catalog/api.md` (`backstage/backstage` at `184acad`, read from a local clone).
- Flux: [Receivers and the reconcile annotation](https://fluxcd.io/flux/components/notification/receivers/) (secondary; not re-read in this session).
- Argo CD: [Application refresh annotation](https://argo-cd.readthedocs.io/en/stable/user-guide/commands/argocd_app_get/) (secondary; not re-read in this session).
- [ocean.md](../ocean.md) for Ocean's resync model.
