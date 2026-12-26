# Connector Adapters and Portal Connectors: Airbyte, Singer and First-Party Sources

*Status: partly decided and partly built, 2026-12-05. D01M944WKK8VSJEPRFPPDH137R7 takes §9
decisions 1, 3 and 6, and the Argo CD part of 4. The Singer adapter (phase P1, checked against MeltanoLabs
`tap-csv` but without its L5 run on `tap-postgres`) and the Argo CD connector (the Argo CD part of P3) are built; §8.1 lists where
they differ from this plan. The rest is a proposal. This doc plans two adapters that
run unmodified Singer taps and Airbyte sources as Seikika connectors, a first set of first-party
connectors chosen from what four developer portals cover, the tests that would show the adapters
work, and a benchmark for whether Seikika is a better provider of portal data than a general data
pipeline. §9 lists the decisions to take. It is about the box (two new standard slots, for Singer
and Airbyte output, like SARIF for findings) and about tools (first-party connectors, which are
standalone tools), in the sense of [seikika-and-tools.md](./seikika-and-tools.md). It serves the
package author SDLC (adapters and connectors are packages) and the operator SDLC (configuring and
trusting them). The protocol it builds on is [connector-control.md](./connector-control.md).*

---

> **Partly replaced, 2026-12-26.** On-call, issue, error and quality tools are read for a component's page by the `http`
> connector and `packages/tools` ([D01MAR2918JH5W2SB8DNP1JS1DK](../decisions/D01MAR2918JH5W2SB8DNP1JS1DK.md),
> [tool-panels.md](./tool-panels.md)). The adapters remain the way to load a tool's history. SonarQube no longer needs a
> connector of its own for this.

## 1. Conclusion

Thread the needle by splitting the work along one line. Extraction is a solved, shared problem,
so take it from Singer and Airbyte. What a developer portal adds on top of extraction is Seikika's,
so keep it in Seikika.

| Concern | Who supplies it | Why |
|---|---|---|
| Reading many record types from many APIs: auth, pagination, rate limits, schemas | **Singer taps and Airbyte sources, run unchanged** through two adapters | 655 MeltanoHub extractors and 589 active Airbyte sources exist; Seikika should not rewrite them |
| Scoped refresh by id, completion at a snapshot, explicit deletes, delete protection | **Seikika's protocol and hub** | Neither ecosystem has fetch-by-id or a delete message (§2.3); both leave deletion to the destination |
| Identity, ownership, relations between entities | **Seikika mappings, shipped as packages** | Neither protocol has relations or ownership; they are implicit in join streams such as `group_members` |
| Sources where actions run, or no tap or source exists | **First-party connectors** | The tool that reads a system also acts on it ([D01M93WWPNRQ4ZACJ7HX61CPY54](../decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md)), and a Singer tap or Airbyte source only reads. Kubernetes, Argo CD and SonarQube have no Airbyte source or Singer tap, and deploy actions need verified reads |

**Recommendations:**

1. **Build both adapters on one sans-IO translator.** Start with Singer, then Airbyte. The Singer
   protocol is smaller, its SDK is Apache-2.0, and its gold SDK taps (`tap-postgres`,
   `tap-github`) can mark full-table snapshots. Airbyte comes second for breadth: on-call, incident,
   error-tracking and identity sources that Singer covers poorly or only through Airbyte wrappers
   (§2.2).
2. **Keep Python out of the default image** ([D45](../decisions/D01M7V8P2VW0000000000000000.md)).
   The adapters are Rust connectors. The operator supplies the tap's runtime: a virtualenv, a
   derived image of their own, or a remote adapter beside Docker. Seikika does not ship ELv2
   connectors (§7).
3. **Adapters declare only what they can keep.** Every selected stream gets `resync`, but a resync
   deletes only where the source can prove a complete read (§2.4); elsewhere it only adds and
   updates. Streams with an incremental cursor get `since`. No stream gets `external_ids` by
   default, and no adapter declares `actions`: actions and their verification `refresh` need a
   connector that can act and look up by id
   ([D01M93WWPNRQ4ZACJ7HX61CPY54](../decisions/D01M93WWPNRQ4ZACJ7HX61CPY54.md)). Phase 1 makes
   `seikika validate` refuse an `expect.refresh` whose connector declares no matching scope; today
   it checks only that the connector and kind exist.
4. **Build three first-party connectors next: Kubernetes, Argo CD and SonarQube.** They are covered
   by three or four of the four portals surveyed, have no ETL source, and run hermetically in CI
   (kind, an Argo CD install, the SonarQube community image). Cover PagerDuty, Opsgenie, incident.io,
   Jira, Sentry, Datadog, Okta and Entra with adapter **mapping packages** first. Build one of them
   first-party only if the benchmark shows the adapter path fails a portal task (§6).
5. **Do not build a first-party Postgres connector.** No portal surveyed treats Postgres as a
   catalog source (§5.3). Use Postgres as the adapters' hermetic test bed through `tap-postgres`,
   and as the store of the benchmark's general-data arm.
6. **Prove the claim before widening it.** Pre-register a DX Benchmark: the same sources through
   Seikika against the same taps loaded into Postgres by Meltano, and against Port Ocean, on portal
   tasks (verified refresh after an action, deletes under faults, owner and on-call answers). A
   loss is published and narrows the claim (§6).
7. **Fix the probes first.** The Singer and Airbyte probes treat `ACTIVATE_VERSION` as the end of
   a snapshot and drop the per-stream cursors in Airbyte `GLOBAL` state. The sources say otherwise.
   An SDK tap stopped by SIGTERM also writes state and exits 0, so an exit code cannot prove a
   complete read (§2.4).

**The claim this plan tests:** for portal data, Seikika is a better neutral provider than a general
data pipeline. "Neutral" means vendor-neutral: any portal could consume the same connectors, and
the extraction is the community's, not ours. "Better" is defined by §6's measures, not asserted.

---

## 2. What Singer and Airbyte give, and what they lack

### 2.1 The two protocols

| | Singer | Airbyte |
|---|---|---|
| Spec | getting-started SPEC 0.3.0; `ACTIVATE_VERSION` and `BATCH` from singer-python and the Meltano SDK | airbyte-protocol, release 0.19.0 (MIT) |
| Commands | `tap --config [--state] [--catalog]`, `--discover`; SDK taps add `--about`, `--test` | `spec`, `check`, `discover`, `read --config --catalog [--state]` |
| Records | `RECORD {stream, record, time_extracted?, version?}` | `RECORD {stream, namespace?, data, emitted_at}` |
| Keys | `SCHEMA.key_properties` | `source_defined_primary_key` (paths) or the configured `primary_key` |
| State | `STATE {value}`, one blob per tap | `STATE` of type `STREAM` (per stream), `GLOBAL` (`shared_state` plus required `stream_states[]`) or `LEGACY` |
| End of a full read | `ACTIVATE_VERSION`, experimental, sent **before** the records by SDK taps and only when `emit_activate_version_messages` is set | `TRACE STREAM_STATUS COMPLETE`: "completed executing without interruption or error" |
| Deletes | None. `_sdc_deleted_at` in record data from log-based taps | None. `_ab_cdc_deleted_at` in record data from CDC sources |
| Errors | Non-zero exit; stderr | `TRACE ERROR` with `failure_type`: `system_error`, `config_error`, `transient_error` |
| Progress | None in the spec | `TRACE ESTIMATE`, which the Python CDK never emits |
| Credential write-back | 0.3.0 lets a tap rewrite its config file | `CONTROL CONNECTOR_CONFIG`, which the platform must persist |
| Bulk | `BATCH {encoding, manifest[]}`: jsonl or parquet files | `RECORD.file_reference`, for file-based sources |

### 2.2 The catalogs

| | Singer (MeltanoHub) | Airbyte |
|---|---|---|
| Size | 655 extractors, 1,076 variants | 615 sources, 589 not archived |
| Quality signal | Variants: gold 146, silver 363, bronze 263, unknown 304 | certified 71, community 517, one unlabelled |
| Runs without Docker | SDK and classic taps, via pip | 513 manifest-only (via `source-declarative-manifest`, MIT CDK) and 54 PyPI-published Python sources; 22 Java sources need a JVM or Docker |
| License | SDK Apache-2.0; taps vary | CDK and protocol MIT; **606 of 615 sources ELv2**, 9 MIT (all minor) |
| Caveat | 244 variants are `tap-airbyte-wrapper` running an Airbyte Docker image | 53 manifest-only sources, including github, gitlab and jira, ship `components.py`, which runs only with `AIRBYTE_ENABLE_UNSAFE_CODE=true` |

For the systems a portal needs (§5), Singer adds no coverage Airbyte lacks. Its value is a smaller,
permissively licensed protocol with gold-quality taps for the systems it does cover.

### 2.3 What neither has

| Portal need | Singer and Airbyte | Seikika |
|---|---|---|
| Re-read one record by id | No command for it | `refresh {external_ids}` with `not_found` |
| Know when fresh data is visible | No; a destination commits on its own schedule | `GET /v1/commands/{id}?wait` returns the snapshot |
| Explicit delete | Only CDC fields in the record, read by destinations | `delete` and `not_found`, and resync reconciliation with a 90% hold |
| Relations and ownership | Implicit foreign keys and join streams | CEL mappings, refs, per-field source of truth |
| Push a change event | No (Airbyte has no connector-initiated work; a Singer tap is one run) | `open` (connector-control §4) |

### 2.4 Corrections to the existing probes

The probes in `crates/seikika-connect-core/tests/probes/` hand-translate source messages. Their
assumptions, and two the probes do not reach, do not match the sources:

| Probe says | Source says | Adapter rule |
|---|---|---|
| `ACTIVATE_VERSION` ends a full-table sync (`singer.rs`) | SDK taps send it **first**, once per partition, and only when `emit_activate_version_messages` is set (`singer_sdk/streams/core.py`) | The adapter sets that flag. A Singer stream's snapshot is done only when the tap sent `ACTIVATE_VERSION v` for every partition of it, every record of that stream carried version `v`, the adapter sent the tap no signal, and the tap exited 0. A tap without the `activate-version` capability never closes a snapshot |
| A killed source fails | SDK taps catch SIGTERM, write state and `sys.exit(0)` (`singer_sdk/tap_base.py`, `plugin_base.py`) | A run the adapter signalled, for cancel or a deadline, ends `cancelled` whatever its exit code, closes no snapshot and keeps no cursor |
| `STREAM_STATUS COMPLETE` closes the snapshot (`airbyte.rs`) | An incremental stream also ends `COMPLETE` | A stream closes a snapshot only when it was configured `full_refresh`, read with no input state, ended `COMPLETE`, no `TRACE ERROR` was sent, the adapter sent no signal and the source exited 0 |
| `GLOBAL` state is the connector's cursor (`airbyte.rs`) | `GLOBAL` also carries required `stream_states[]`, and `shared_state` is one position (a CDC log offset) for all streams | `shared_state` becomes `connector_state`; each `stream_states[i]` becomes that kind's cursor; the whole message is kept as one checkpoint. A source that sends `GLOBAL` is always read with every configured stream selected, so a read of some kinds never moves the shared position past the others' changes |
| — | A Singer `STATE` is one blob, and a run that selects some streams writes a blob with only theirs | The adapter merges Singer state per stream into the kept `connector_state`, never replacing other streams' bookmarks |

Phase 1 rewrites both probes to feed **real** Singer and Airbyte message text through the
translator, keeping their assertions where they still hold.

---

## 3. The adapters

### 3.1 Shape

| Part | Where | What it does |
|---|---|---|
| Translator | A sans-IO module per protocol, in the adapter crates | Source message → Seikika messages; no I/O, an injected clock, as in `seikika-connect-core` |
| Process driver | Shared, in `seikika-connect` (the Rust SDK), if both adapters need it | Spawns the source in its own process group, writes config, catalog and state to a private temp dir (mode 0600, deleted after), streams stdout, tails stderr, sends SIGTERM then SIGKILL on cancel or deadline |
| `seikika-connector-singer` | New crate | `register` from `--discover` (or `--about`); runs the tap per command; `--target` mode (§3.5) |
| `seikika-connector-airbyte` | New crate | `register` from `spec` + `check` + `discover`; runs `read` per command |

Both are scored by `maintainer-connector` like every first-party connector. Two crates and one
shared SDK module, not a new framework crate: run `pnpm check:coupling` on the change
([module-coupling.md](./module-coupling.md)).

### 3.2 Configuration

```yaml
connectors:
  - name: pagerduty
    package: builtin:airbyte
    runtime: in-image
    config:
      source:
        command: [/opt/taps/sdm/bin/source-declarative-manifest]
        manifest: /opt/taps/pagerduty/manifest.yaml     # Airbyte manifest-only sources
        version: 0.2.17                                 # recorded in register and the meta catalog
        allowCustomCode: false                          # components.py stays off unless set
      sourceConfig: {token: "${secret:pagerduty-token}"}
      streams:
        services: {kind: service, key: [id]}
        users:    {kind: user, key: [id]}
        teams:    {kind: team, key: [id]}
    records: [service, user, team]
    freshness: {service: 1h, user: 1h, team: 1h}
```

`streams` selects what is read. A stream with no key, from the source or from config, is refused
at registration: without a stable key a record has no stable external id. Mappings read records as
`pagerduty/service` like any other connector's. `sourceConfig` is resolved from the operator's
secret backend and given only to the source process.

### 3.3 The mapping

| Seikika | Singer | Airbyte |
|---|---|---|
| `register.capabilities` | `--discover`: `resync` for each selected stream; `since` where `valid-replication-keys` is non-empty and `forced-replication-method` is not FULL_TABLE (`replication-method` is not discoverable; the adapter sets it in the catalog it passes) | `discover`: `resync` for each selected stream; `since` where `incremental` is supported |
| `resync {kinds}` | Run with those streams selected, `replication-method: FULL_TABLE` where not forced otherwise, no state for them | `read`, those streams `full_refresh` / `overwrite`, no state (all streams for a `GLOBAL` source, §2.4) |
| `refresh {since}` | Run with `--state` set to the kept, merged state and `replication-method: INCREMENTAL` with the configured `replication-key` | `read`, `incremental` with its `cursor_field` and a `destination_sync_mode` (both required in a configured catalog), with the kept state |
| `refresh {external_ids}` | Not offered (§3.6) | Not offered (§3.6) |
| `cancel`, deadline | SIGTERM to the process group, SIGKILL after 5 s | The same |
| `record` | `RECORD`; `externalId` from `key_properties`; `observed_at` from `time_extracted`, else the read time | `RECORD`; `externalId` from the primary key; `observed_at` from `emitted_at` |
| snapshot done | §2.4 rule | §2.4 rule |
| `delete` | A record whose `_sdc_deleted_at` is set | A record whose `_ab_cdc_deleted_at` is set |
| `state` | `STATE.value`, merged per stream into `connector_state` (§2.4) | `STREAM` → kind cursor; `GLOBAL` → both (§2.4); `LEGACY` → `connector_state` |
| `progress` | Not available | `TRACE ESTIMATE`, when a source sends it |
| `complete` | Signalled by the adapter → `cancelled`; else exit 0 → `succeeded` (`partial` if records were quarantined); else `failed` | Signalled → `cancelled`; else no `TRACE ERROR` and exit 0 → `succeeded`; `transient_error` → `failed`, retryable; others → `failed` |
| log | stderr lines, level `info` | `LOG` messages; stderr as `warn` |
| Credential write-back | Refused (below) | `CONTROL CONNECTOR_CONFIG`: refused (below) |
| `BATCH` | Read jsonl from local `file://` URLs only; parquet and remote URLs refused. Batch files carry no `version`, so a stream read by `BATCH` closes no snapshot | `file_reference` refused |

**External ids** are `<connector>:<stream>/<k1>/<k2>…`, each key value in canonical JSON with `/`
and `%` percent-encoded. A record whose key is missing or null is quarantined (connector-control
§5), not dropped silently.

**State is a checkpoint.** Both protocols mean "everything before this message is done". The
adapter forwards state in stdout order, tagged with the command. The hub keeps a cursor when its
command succeeds fully or partly (connector-control §4), so the adapter adds two rules of its own:

- After the first quarantined record of a stream, it forwards no more state for that stream. A
  `partial` run must not move a cursor past a record it dropped, or that record would not come back
  until a resync.
- A run it signalled forwards no state at all, even though an SDK tap writes state on SIGTERM.

**Incremental streams never delete.** A kind fed only by incremental reads only grows, apart from
CDC deletes. Operators who need deletes schedule a resync through `freshness`.

**Credentials.** [D01M93GXHGQVMN7Q3B32YEERTHZ](../decisions/D01M93GXHGQVMN7Q3B32YEERTHZ.md) keeps
credentials out of the protocol and already answers this case: an adapter saves Airbyte's
`CONNECTOR_CONFIG` through the token store, which is built when a connector first needs it. The
adapters are that first need for any source with a rotating credential. So either the token store
ships with the Airbyte adapter, or a new decision amends D01M93GXHGQVMN7Q3B32YEERTHZ to let the
adapter refuse such sources for now (§9). Refusing must happen at registration, from the source's
spec (`advanced_auth`, a refresh-token field), not on the first `CONTROL` message. By then a
single-use refresh token is already spent and the temp config deleted, so the account would have
to be authorized again. A Singer tap that rewrites its config is treated the same way. Airbyte's
own platform logs a failed save and carries on; the adapter does not.

### 3.4 Runtime and packaging

| Source | How it runs | Fits D45 |
|---|---|---|
| Singer tap, pip-installable | Operator's virtualenv on the host, or a derived image `FROM` Seikika's | Yes: Python is the operator's, not in our image |
| Airbyte manifest-only | `source-declarative-manifest` (MIT CDK) in the operator's virtualenv, with the manifest pinned by version | Yes, the same way |
| Airbyte Python on PyPI | The same | Yes |
| Airbyte Java (source-postgres and 21 more) | `runtime: remote`: the adapter runs beside Docker and pushes to `/v1/ingest` with `batch_sequence` | Yes: the portal image is unchanged |

The adapter runs under the same supervision as other in-image connectors (restricted environment,
Landlock when required). `seikika doctor` gains a check that each configured source command exists
and answers `--about` or `spec`. Pinning follows
[D90](../decisions/D01M7WVNEYT0000000000000000.md): the adapter is builtin; the source is pinned by
version and, for manifests, by SHA-256 in `seikika.lock`.

### 3.5 Singer target mode

`tap-x --config c.json | seikika-connector-singer --target --push https://portal` reads a tap's
output from a pipe and sends it with `open` (connector-control §4), so a Meltano pipeline can add
Seikika as a loader without changing its tap. Meltano saves the last `STATE` a target writes to
stdout, so the target writes the last state it received only after its opened command completes
`succeeded`, and writes nothing otherwise. Opened work is never redelivered, so a broken pipe
fails that command and leaves Meltano's bookmark where it was; the next run reads from there again. An Airbyte destination equivalent needs a
destination image and the Airbyte platform. It is out of scope.

### 3.6 Scoped refresh by id

This is the gap that matters for action verification. In the order they would be built:

| Option | What it costs | When |
|---|---|---|
| **Not offered** | `seikika validate` refuses an action whose `expect.refresh` needs it (added in phase 1) | Default, from phase 1 |
| **Filtered read** | `lookup: scan` on a stream: a full read of that stream, emitting only the requested ids, and `not_found` for the rest once the read is complete. Correct but slow, and refused above a declared row cap | Phase 2, if a mapping package needs it |
| **Lookup overlay** | For an Airbyte manifest-only source, a per-stream request template (`GET /services/{id}`) using the manifest's own authenticator and base URL | Only after a spike shows the CDK can run one stream with an overridden path, and the benchmark shows the need |
| **First-party connector** | A connector per system | When the benchmark shows the adapter path fails a task |

---

## 4. The test suite

The suite has to show two things. The adapters keep Seikika's guarantees whatever a source prints,
and they lose no fact a real tap or source reports.

| Layer | What it proves | Where | Runs |
|---|---|---|---|
| **L0 Golden transcripts** | Each source message maps exactly as §3.3 says | `crates/seikika-connector-{singer,airbyte}/tests/golden/*.in.ndjson` → `*.out.ndjson` | Every PR |
| **L1 Properties** (proptest) | External-id encoding is injective and stable; no `delete` or snapshot marker without §2.4's rule; any truncation of stdout yields no deletes and no kept cursor; interleaved streams never mix cursors | Translator unit tests | Every PR |
| **L2 Probes, made real** | The hub's intended semantics hold for real message text | Rewritten `tests/probes/singer.rs` and `airbyte.rs` | Every PR |
| **L3 Conformance kit** | The adapter passes `seikika connector test` as a scan-only connector | A replay source: a test binary that prints a committed transcript and honours `--state`, `--catalog` and signals | Every PR |
| **L4 Recorded real output** | Real taps' and sources' output, as they print it, goes through | Transcripts captured from pinned versions against hermetic upstreams, committed with tool, version, command and SHA-256 | Every PR (replay); re-recorded when a pin moves |
| **L5 Live and hermetic** | The adapters work with the real processes | `tap-postgres` (gold, SDK) against Postgres 16 (the image already pinned in `extensions/connectors/tests/postgres.py`); a manifest-only Airbyte source against the connector-ab HTTP fixture; Airbyte `source-gitlab` (which ships `components.py`, so this job sets `allowCustomCode: true`) and `tap-gitlab` against the GitLab CE harness (`scripts/gitlab/harness.sh`) | Nightly and on a label |
| **L6 Differential** | The adapter path loses no fact the first-party path has | GitLab through each adapter and through the first-party `gitlab` connector on one GitLab CE seed; after mapping, shared fields must match byte for byte, and every difference is listed. Deletes are compared for Airbyte only: the default `tap-gitlab` lacks `activate-version`, so the Singer path is expected to keep deleted projects, and the test asserts that it does | With L5 |
| **L7 Faults** | No guarantee breaks under a misbehaving source | The replay source injects: SIGKILL mid-stream; SIGTERM, then state, then exit 0 (what SDK taps do); a truncated line, including one after another stream's `COMPLETE`; a missing `COMPLETE`; state before its records; a transient `TRACE`; exit 0 without a marker; a null key followed by state; an 8 MiB record; a stderr flood; a hang past the deadline | Every PR |
| **L8 Drift** | A new CDK, SDK or source release does not change the output | L4 and L5 against the latest releases | Scheduled |

**L7's invariants** are the six of `seikika_connect_core::sim`, plus four for adapters:

1. No `delete` and no reconciliation unless the stream's snapshot is done by §2.4's rule.
2. No cursor is kept from a run the adapter signalled or that failed, and no stream's cursor moves
   past a record of that stream that was quarantined.
3. No source process outlives its command by more than 5 s.
4. No secret appears in stdout, logs, quarantine, problem responses or a transcript. A new probe
   puts canary values in `sourceConfig`, in a `CONTROL CONNECTOR_CONFIG` and in a rewritten Singer
   config, and searches every output for them. (`compat.rs` checks message field names, not values,
   so it does not cover this.)

The sandbox cards (`extensions/connectors/sandbox`) gain one Singer and one Airbyte card if the
translators compile to WebAssembly with `seikika-connect-wasm`. This is optional; it is not a gate.

**Not claimed:** that every tap or source works. The suite claims the adapter's guarantees for any
output, and correct translation for the pinned sources it runs.

---

## 5. First-party connectors for the portal

### 5.1 What portals cover

Coverage across four portals: Port Ocean's 54 integrations, Backstage (22 core catalog modules,
community plugins, Roadie, the 331-entry plugin directory), Cortex's entity integrations and
OpsLevel's integration enums. Read from their repositories (Sources). This is breadth of coverage,
not usage: no install or download counts were available.

| System | Portals (of 4) | Airbyte source | Singer tap (default variant) | Hermetic in CI | Seikika today |
|---|---|---|---|---|---|
| GitHub, GitLab | 4 | Certified (ELv2, `components.py`) | gold / silver | GitLab CE yes; GitHub no | **Shipped** |
| AWS | 4 | No inventory source (CloudTrail, S3, DynamoDB and SQS read data, not resources) | — | Partly (LocalStack's repo is archived) | — |
| PagerDuty | 4 | Community | silver, maintenance unknown | No (SaaS) | — |
| Opsgenie, incident.io | 4 | Community; certified | none | No | — |
| Datadog, Sentry | 4 | Community; certified | silver | Sentry self-hosted is heavy | — |
| SonarQube | 4 | **None** (sonar-cloud only) | Only `tap-sonar-cloud`, an Airbyte wrapper | **Yes** (community image) | — |
| Snyk | 4 | **None** | none | No | — |
| Kubernetes | 3–4 | **None** | none | **Yes** (kind) | — |
| Jira | 3 | Certified (`components.py`) | silver, SDK | No (Data Center needs a licence) | — |
| Argo CD | 3 | **None** | none | **Yes** (in kind) | — |
| Jenkins | 3 | **None** | none | Yes | — |
| OpenAPI files | 3 | — | — | Yes | Partly, via git-files |
| Okta, Entra | 2; 1 | Community | Okta: Airbyte wrapper; Entra: none | No | SCIM receives pushes |
| Grafana | 2 | Community | — | Yes | **Shipped** |
| Cloudflare | 0 | — | — | No | **Shipped** |
| Postgres | 0 | Certified (Java) | gold, SDK | Yes | — |

### 5.2 Which path for which system

**Build a first-party connector when one of these holds:**

- no maintained tap or source exists;
- actions run there: under D01M93WWPNRQ4ZACJ7HX61CPY54 the connector that acts is the one that
  reads, and an action's check is a `refresh` by ids or selector, with `not_found`;
- the system pushes changes, so `open` beats polling.

**Otherwise ship a mapping package** over an adapter: kinds, CEL mappings, fixtures and
`seikika test`, under `packages/`, with no extraction code.

| Wave | Path | Systems | Why |
|---|---|---|---|
| 1 | First-party | **Kubernetes** | 3–4 portals, no ETL source, hermetic with kind. Watch events map to `open` and explicit `delete`; a GET is a true lookup. It exercises the protocol features added for connectors like it |
| 1 | First-party | **Argo CD** | 3 portals, no ETL source, installs into the same kind cluster. Application sync and health verify deploy actions, which needs lookups by id |
| 1 | First-party | **SonarQube** | 4 portals, no Airbyte source, an official community image. Quality gates are scorecard evidence, and a scoped refresh after an analysis verifies it |
| 1 | git-files | **OpenAPI and AsyncAPI files** | 3 portals; a parser in the existing connector, not a new one |
| 2 | Mapping package | **PagerDuty, Opsgenie, incident.io** | On-call ownership is a core portal fact, and reads in bulk suffice. Test with recorded fixtures, since all three are SaaS |
| 2 | Mapping package | **Jira, Sentry, Datadog, Linear, LaunchDarkly** | Bulk reference data; certified or gold sources exist for most |
| 2 | Mapping package | **Okta, Entra** | First check what SCIM already gives; the sources are community quality |
| 3 | Decide after §6 | AWS, Snyk, Jenkins, PagerDuty first-party | AWS and Snyk have no hermetic test and no general source; PagerDuty moves to first-party only if the benchmark shows on-call actions need lookups |

This re-cuts the first-party list in [plan.md](../plan.md) §4.6. Of its sixteen entries, only
Kubernetes, Argo CD and SonarQube are first-party in wave 1. PagerDuty, Opsgenie, Datadog, Jira,
Linear and Okta/Entra become mapping packages first. This plan does not decide Bitbucket,
Prometheus, Google, the Backstage import or the SBOM scanner; they stay as plan.md lists them.

### 5.3 Postgres

No portal surveyed lists Postgres as a catalog source. It appears as the portal's own store, and
as database inventory read through cloud APIs (Ocean's AWS RDS exporter, Roadie's
`AWSRDSProvider`). Internal registries reach portals through generic HTTP connectors (Ocean
`custom`, OpsLevel `integration_custom`). So a first-party Postgres connector would serve the
general data use case, not the portal one. Postgres still has two jobs here: `tap-postgres` is the
adapters' hermetic test bed, and Postgres is the store of the benchmark's general-data arm. An
operator with a registry in Postgres uses `tap-postgres` through the Singer adapter.

### 5.4 The declarative HTTP connector

[plan.md](../plan.md) §4.6 plans a first-party declarative HTTP connector. Airbyte's manifest-only
format is that: 513 active sources, run by an MIT runner. If phase 2 confirms that manifests run
well through the adapter, drop the first-party design and point authors at Airbyte manifests. A
manifest an operator writes is their own, so the ELv2 question does not arise.

---

## 6. The benchmark: portal provider against general data pipeline

A DX Benchmark ([dx-benchmarks.md](./dx-benchmarks.md)) that measures the operator SDLC and the
user SDLC. Register it with the [benchmark authoring skill](../../.agents/skills/author-benchmark/SKILL.md)
(proposal, controls, grader challenge, independent claim-fit review) before any arm runs. What
follows is the draft to challenge, not the registration.

**Claim if it wins:** for portal tasks, sources served through Seikika's protocol (adapters and
first-party connectors) give a correct, verified catalog faster and with fewer wrong states than
the same sources loaded into Postgres by a general data pipeline, and no worse than Port Ocean.
**Claim abandoned if it loses:** that the protocol's rigor pays for itself in portal outcomes. A
loss to the general-data arm reopens the question of adopting Airbyte or Singer as the connector
layer outright.

| | A: Seikika | B: General data (the claim's rival) | C: Port Ocean (strongest portal rival) |
|---|---|---|---|
| Extraction | Kubernetes and Argo CD first-party; GitLab, PagerDuty fixture and Postgres registry through the adapters | The same taps and sources through Meltano and Airbyte into Postgres, on a schedule | Ocean's argocd, gitlab and pagerduty integrations, and Port's Kubernetes exporter (a separate repository, not read for this plan) |
| Read path | Seikika API and MCP | SQL, plus whatever the agent builds | Ocean's mapped entities |

**World:** kind with Argo CD and three apps; GitLab CE from the harness; a recorded PagerDuty API
fake; a Postgres "service registry" table. All hermetic, pinned and seeded.

| Task | Measure | Unit |
|---|---|---|
| T1 Verify an action: sync an Argo CD app, archive a GitLab project | Time from the change until the read path shows the new state, with proof it came from a read after the change. In A the first-party connectors make the change as a `run`; B and C cannot act, so the same script makes it through the system's API, and the clock starts when that call returns | Seconds (median and p95 over 20 runs) |
| T2 Deletes under faults: remove three projects and one app, then kill the source mid-run, then run it cleanly | Live entities lost and deleted entities still shown, after each run | Count |
| T3 Answer: who owns X, is it deployed and healthy, who is on call | Correct answers, and agent tool calls | Count |
| T4 Add a kind: users from PagerDuty | Agent tool calls and diff size, at equal correctness | Count, lines |

**Draft bar** (to be challenged, then frozen): A wins T1 if its median is at most a tenth of B's.
A wins T2 if it has zero wrong states while B has any. T3 and T4 are wins only at equal correctness
and at least 20% fewer calls. Against C, A must not lose T1 or T2. **Controls:**

- a slow, correct arm (B with a one-hour schedule) must miss T1;
- a fast arm that deletes on any failed read must fail T2;
- A itself must pass both.

**What it cannot show:** usage at scale, SaaS behaviour beyond recorded fixtures, or authoring
cost in general (connector-ab measured that, and Seikika did not win).

---

## 7. Risks

| Risk | Mitigation |
|---|---|
| **ELv2.** 606 of 615 Airbyte sources, PyAirbyte and every portal-relevant source are ELv2, which forbids offering the software to third parties as a hosted or managed service | Seikika never bundles or redistributes ELv2 sources; operators install them. A hosted Seikika that runs them needs legal review first [inference, not legal advice] |
| **Custom code.** github, gitlab and jira manifests ship `components.py` | `allowCustomCode` defaults to false and is named in `seikika plan` output when set |
| **Python cost.** Startup and memory per run | Measured in L5; freshness stays at minutes, not seconds; Kubernetes and Argo CD, which need seconds, are first-party |
| **Drift.** The protocol moves slowly (0.19.0 dates from 2025-10-10), but the CDK, the SDK and individual sources change often | Pins, L4 transcripts and L8 |
| **Uneven tap quality.** MeltanoHub lists 304 variants of unknown quality | Mapping packages name a pinned variant, gold or certified where one exists |
| **Rate limits.** ETL sources read everything | Prefer `since`; resyncs follow `freshness`; `TRACE STREAM_STATUS` `RATE_LIMITED` becomes a hold, like a spent `rate_limit` |
| **Sprawl.** Two connectors, a shared module and packages | No new language in the image; a new maintained language in tests is recorded in `.seikika/coverage.json` |

---

## 8. Phases

No time estimates (D25). Each phase ends in an exit check.

| Phase | Work | Exit |
|---|---|---|
| **P0 Spike** | Run a manifest-only Airbyte source and an SDK tap (`tap-postgres`) without Docker; capture their output | Transcripts committed with provenance; the §2.4 rules confirmed or corrected against them; recorded in [the research log](../research-log/2026-12-05-connector-adapters-and-portal-coverage.md). Not done here: running third-party code was refused in the session that wrote this plan |
| **P1 Singer adapter** | Translator, process driver, L0–L3, L7; probes rewritten | Kit passes as a scan-only connector; `seikika validate` refuses an `expect.refresh` whose connector declares no matching scope; `tap-postgres` L5 on 50,000 rows with a full resync deleting the removed rows and an incremental `since`; all L7 invariants hold |
| **P2 Airbyte adapter** | The same for Airbyte; `GLOBAL` state; `transient_error` retries | Kit passes; a manifest-only source L5 against the HTTP fixture; L6 GitLab differential with every difference explained |
| **P3 Wave 1 connectors** | Kubernetes, Argo CD, SonarQube; OpenAPI files in git-files | Each passes the kit with `external_ids` lookups, runs in a hermetic CI job, and reaches `maintainer-connector` gold. Argo CD also offers a sync action through `actions`, whose `expect.refresh` verifies it |
| **P4 Mapping packages** | PagerDuty, Opsgenie, incident.io, then Jira, Sentry, Datadog | Each passes `pnpm --silent verify:package` on recorded fixtures |
| **P5 Benchmark** | §6, registered and challenged first | Results published as written; friction triaged; entry in `.seikika/benchmarks/` |
| **P6 Decide** | Apply the results | A wave-3 system moves to first-party only on a lost task; a loss to arm B narrows the claim in this doc and in connector-control §1 |

### 8.1 Progress

| Phase | Built | Not yet |
|---|---|---|
| P0 | A transcript and catalog captured from MeltanoLabs `tap-csv` 1.2.0 (Singer SDK 0.54.9), committed as `examples/singer/tap/` and golden case 23; the §2.4 rules held on it (below) | A transcript from an Airbyte source |
| P1 | `crates/seikika-connector-singer`: translator, process driver, 23 golden transcripts (L0), one of them `tap-csv`'s own output, property tests (L1), the conformance kit against a replay tap (L3), fault injection with a shell tap (L7). `scripts/singer-acceptance.sh` reads `examples/singer` live and compares with its fixture. `seikika validate` refuses a refresh by a scope the connector does not declare (`xref.refresh-scope`) | The probe rewrite (§2.4); L5 with `tap-postgres`; target mode (§3.5) |
| P3 | `crates/seikika-connector-argocd` with the `sync` action, verified against a real Argo CD 2.6.15 ([research log](../research-log/2026-12-05-the-argo-cd-connector-against-a-real-argo-cd.md)); `crates/seikika-connector-kubernetes`, verified against k3s 1.34.1 (D01MAP48TAJWBHMQ4JQ8W2V42N0, [design](./kubernetes-workloads.md)) | SonarQube |

Against `tap-csv` 1.2.0 the adapter passed the conformance kit (12 of 12) and read the example the
same as its fixture. The SDK sends `ACTIVATE_VERSION` once, before the records, with a version in
seconds, and the adapter closed the snapshot after the clean exit. A cancel during a 2,000,000-row
read ended the command `cancelled` with no `snapshot_complete` and no cursor, and left no tap
process running.

The Singer adapter differs from §3 where the plan left a choice open or was silent:

| Point | What the adapter does | Why |
|---|---|---|
| A record set aside (no `SCHEMA` yet, or a key missing) | Blocks the stream's `snapshot_complete` as well as its cursor | A snapshot that omits a record it could not place would delete that record |
| A line that names no stream | Drops every cursor of the run | The adapter cannot tell which stream's bookmark it affects |
| `BATCH` | An error | Reading batch files needs storage access the adapter does not have |
| A tap that rewrites its config file | Fails the run | §3.3 leaves rotating credentials out |
| `since` | Registered only for a stream with a replication key | Without one there is no bookmark to resume from |
| External IDs | String key values are quoted (canonical JSON) | An integer `1` and a string `"1"` stay distinct |
| Integer keys beyond 64 bits | Set aside like a missing key | `serde_json` reads them as floats, so two could share an ID |
| `ACTIVATE_VERSION` without a version | Keeps the snapshot open | It cannot show that every record carried the read's version |
| Mapped record data | Not redacted | Records are the tap's output; only the tap's stderr and the adapter's own errors and logs carry config values |
| Tap stderr | Passed to the adapter's stderr, not sent as `log` messages | It is unstructured; the host already collects a connector's stderr |
| `maintainer-connector` silver | `reports-missing-ids` exempts a connector that declares no `external_ids` refresh | A scan-only adapter is never asked for an ID it could miss |

## 9. Decisions to take

| # | Decision | Recommended |
|---|---|---|
| 1 | Do Singer and Airbyte output become standard slots, run by builtin Rust adapters with operator-supplied runtimes, which read and never declare `actions`? | Yes |
| 2 | Do adapters offer `external_ids` refresh? | No by default; a filtered read per stream on request (§3.6) |
| 3 | Does Seikika ship or host ELv2 sources? | Neither, pending legal review |
| 4 | Which first-party connectors come next? | Kubernetes, Argo CD, SonarQube (§5.2), amending plan.md §4.6 |
| 5 | Is the declarative HTTP connector replaced by Airbyte manifests? | Yes, if P2 confirms it (§5.4) |
| 6 | Is a first-party Postgres connector built? | No (§5.3) |
| 7 | Does the token store ship with the Airbyte adapter, or does a new decision amend D01M93GXHGQVMN7Q3B32YEERTHZ so the adapter refuses rotating-credential sources at registration? | Amend: refuse at registration until a mapping package needs such a source (§3.3) |

Each becomes a file in `docs/decisions/` when taken, minted with `python3 scripts/decision-id.py`.

## Sources

Read from repository clones on 2026-12-05. No code from them was run.

- airbytehq/airbyte-protocol @ `79375c2c6cbd8436c9d283be1ba964fc4e85e62d`:
  `protocol-models/src/main/resources/airbyte_protocol/v0/airbyte_protocol.yaml` (message types,
  `AirbyteGlobalState`, `STREAM_STATUS`, `CONTROL`), `CHANGELOG.md`, `LICENSE`.
- airbytehq/airbyte-python-cdk @ `2d5d0d6b984b805904d56ad1c3dbb93639143737`:
  `airbyte_cdk/entrypoint.py` (commands), `airbyte_cdk/cli/source_declarative_manifest/_run.py`
  (manifest injection, `AIRBYTE_ENABLE_UNSAFE_CODE`), `pyproject.toml` (MIT, entry point).
- airbytehq/airbyte @ `128c72134aacb35981ed115f4128bf7025a684e7`, sparse:
  `airbyte-integrations/connectors/source-*/metadata.yaml` (counts by language, support level,
  license), `source-postgres/.../PostgresSourceDebeziumOperations.kt` (`_ab_cdc_deleted_at`).
- airbytehq/PyAirbyte @ `474de0c82de84f804c97c0fef81e426b30a8a451`: `airbyte/_executors/util.py`,
  `LICENSE.md` (ELv2).
- singer-io/getting-started @ `f795829cf36565d10c79a454f65533e9f3454f0e`: `docs/SPEC.md`,
  `docs/DISCOVERY_MODE.md`, `docs/SYNC_MODE.md`.
- singer-io/singer-python @ `f9c3c1870d13eb32684896f20373846606b33a31`: `singer/messages.py`
  (`ACTIVATE_VERSION`, experimental).
- meltano/sdk @ `9928aeff20e9db7b0953bbce79c554432c59384c`: `singer_sdk/streams/core.py`
  (`ACTIVATE_VERSION` sent before records, per partition, opt-in), `tap_base.py` and
  `plugin_base.py` (state written and exit 0 on SIGTERM), `target_base.py` (state written after
  draining), `helpers/capabilities.py`, `helpers/_batch.py`, `sql/sink.py`, `pyproject.toml`
  (Apache-2.0).
- meltano/hub @ `6f59eda0593c5331c454f10b5767970f89b6733e`: `_data/meltano/extractors/` (counts,
  quality, default variants, Airbyte wrappers).
- port-labs/ocean @ `a7cf416331fc2efecb1ad66cfc54cc213ae93051`: `integrations/*/.port/spec.json`.
- backstage/backstage @ `19f610e518402da63e8359d36a93de8ce7fb1174`:
  `plugins/catalog-backend-module-*`, `microsite/data/plugins/*.yaml`, `docker-compose.deps.yml`.
- backstage/community-plugins @ `d64a62266498c94388d5a8fadadf61c8333ee39b`: `workspaces/*`.
- RoadieHQ/roadie-backstage-plugins @ `631b346ce0632af825a9090617c93c5acc6626ec`: `plugins/`.
- cortexapps/terraform-provider-cortex @ `54d145e9ede896531f1a11a517123ff638ceee7e`:
  `docs/resources/catalog_entity.md`; cortexapps/axon @ `26acab9a1517eb3199507234793c1b0b86302299`.
- OpsLevel/opslevel-go @ `496625c1227891bfc46e1e029de8a4b7cae22c1d`: `enum.go`;
  OpsLevel/terraform-provider-opslevel @ `19d590a9e2b5960288c71a16d3b1c2aeda6a1c14`.
- kubernetes-sigs/kind, argoproj/argo-cd, SonarSource/docker-sonarqube READMEs and manifests, for
  hermetic testability (secondary for image availability: Docker Hub was not read).
- This repository: [connector-control.md](./connector-control.md), [ocean.md](../ocean.md),
  [connector-standards.md](./connector-standards.md), `crates/seikika-connect-core/tests/probes/`,
  [extensions/connectors/verification.md](../../extensions/connectors/verification.md),
  `experiments/connector-ab/README.md`.

**Unverified:** what Airbyte's `ql` and `sl` scores mean; how MeltanoHub defines its quality tiers;
whether classic singer-io taps send `ACTIVATE_VERSION` at the end; LocalStack's current terms; and
any usage or install counts for portal integrations, which none of the sources publish.
