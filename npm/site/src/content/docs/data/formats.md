---
title: Observation and dataset formats
description: Look up v1 packet fields, plan options, dataset parts, replay limits and the private store map.
availability:
  requires: [distributed-inputs]
---

| To find out | Read |
|---|---|
| Which measurements to use | Observation plan |
| Which files belong to a portable export | Dataset manifest |
| How to collect each connector's records | [Input plan](/data/plan/) |

Check `seikika report --help` for the options on your build. The [CLI reference](/start/cli/) covers the documentation version.

| Reader option | What the operator approves |
| --- | --- |
| `--observations` | The [observation plan](#observation-plan) and its [packets](#observation-packet) |
| `--dataset` | The [dataset manifest](#portable-dataset) and every part and child it lists |
| `--replay-inputs` | A [private checkpoint](#private-checkpoint) from the same operator and CLI build |

For a [complete snapshot](#complete-snapshot), see the
[export and replay options](#export-and-replay-options) and
[store map](#store-map). Check [encoding and limits](#encoding-and-limits)
before producing files.

The local portal maps records into entities and relations, resolves fields
and applies policy. A successful import can still produce a failing score.

Keep all inputs private. Authenticate the producing job. Verify permissions,
completeness, source times and the expected state independently of the files.
A pin is a trusted SHA-256 digest of exact bytes, written as 64 lowercase
hexadecimal digits. It detects changes after approval. A sender can compute
a valid digest for false data.

## Observation packet

One `seikika.observations/1` JSON object records one completed measurement
for one connector. All fields below are required. The examples follow the
[coverage and lint exercise](/data/collect/).

| Fields | Meaning |
| --- | --- |
| `format` | The packet format shown above |
| `requires` | An empty array |
| `extensions` | A metadata object |
| `scope`, `portal`, `connector`, `issuer` | The namespace for this packet, such as `team`, `app`, `coverage`, `ci` |
| `id`, `attempt` | An immutable packet ID and a separate identity for the original execution |
| `state` | Object with `scheme` and `value`, for example `tree` and `demo` |
| `task` | SHA-256 of the effective task definition |
| `artifact` | SHA-256 of the bytes the producer interpreted |
| `procedure` | Version of the procedure that interpreted those bytes |
| `observed`, `records` | Capture time in positive Unix seconds and a nonempty array of rows |

Each row has `kind`, `externalId`, `observed` and a `data` object.
The pair of kind and external ID must be unique in the packet.
Each row time is positive and no later than the capture time.

For example, the coverage procedure `coverage.py.7.18.0.lines.v1`
reports the number of missed lines. The exercise supplies two rows
for `file:app.py` in separate packets.

| Artifact and row | Local result |
| --- | --- |
| LCOV with all three lines hit. The `lines` row has `{"missed":0}`. | `covered` passes |
| Ruff SARIF with zero results. The `diagnostics` row has `{"findings":0}`. | `clean` passes |

The [example producer](https://github.com/seikika/seikika/blob/main/examples/portable-observations/prepare.py)
hashes each raw file for `artifact`. CLI live capture hashes the serialized
connector rows. A new execution gets a new attempt even if the bytes match.
Reinterpreting one artifact keeps its attempt, state, task, artifact and
time. Give that interpretation a new packet ID and identify its procedure.

## Observation plan

Version 0.13.0 introduced [observation plans](https://github.com/seikika/seikika/blob/8c9d261e0b58db59968e1fda7b22cc664f551bef/examples/portable-observations/README.md).
Use `--observations FILE` to read the operator's
`seikika.plan/1` object with `format`, `scope`, `portal`, `state` and
`sources`. Supply `--observation-state SCHEME:VALUE` separately.
For a transferred plan, use `--observations-sha256` with the approved
**plan** digest. Keep each packet beside the plan as `<sha256>.json`,
using that packet's digest as the file name.

Select one portal and at least one user-declared in-image connector.
Use `--skip` for reserved, generated and remote connectors. Each selected
connector needs exactly one entry in `sources`.

### Matching a packet to a plan

In the [coverage exercise](/data/collect/#score-saved-coverage-and-lint-files-in-ci),
the first element of the packet's `records` array contains the measured
value. These excerpts use a fixed historical time and added whitespace.

```json
{
  "kind": "lines",
  "externalId": "file:app.py",
  "observed": 1767268800,
  "data": {"missed": 0}
}
```

The corresponding element of the plan's `sources` array specifies the
expected ID and field type. Its `sha256` covers the entire original
packet, including the fields outside `records`.

```json
{
  "connector": "coverage",
  "issuer": "ci",
  "procedure": "coverage.py.7.18.0.lines.v1",
  "task": "ff19bb246c1b027f905933341b0495e37a4f8ebb11e6fbf084a904124b0936dd",
  "expected": {"lines": ["file:app.py"]},
  "fields": {"missed": "integer"},
  "maxAgeSeconds": 3600,
  "timestamped": true,
  "sha256": "2466466f9cce0917ee3912d23d8361fd2a6eecb2ca3051cd5a87e1fe1211656d"
}
```

### Observation source fields

| Source fields | Constraint |
| --- | --- |
| `connector`, `issuer`, `task`, `procedure` | Match the packet exactly |
| `expected` | Every declared kind maps to a nonempty list of distinct external IDs, for example `{"lines":["file:app.py"]}` |
| `fields` | One or more required fields on every row. Types are `integer`, `string`, `boolean`, `array` or `object`. |
| `maxAgeSeconds` | 1 through 604800. Both packet and row times must be within the limit and never in the future. |
| `timestamped` | Optional, defaults to false. True exposes every row time to policy. False preserves absent policy timestamps. |
| `sha256` | Exact packet digest for reuse. Omit for a live source. |
| `definition` | Optional connector configuration digest from CLI capture. Preserve it for the matching CLI and manifest. |

Additional data fields can affect policy. Verify their units and meanings
as well as job completion. The reader reserves keys beginning with
`$serde_json::private::` in observation data.

### Observation collection policies

| `seikika report --collection` | Behavior with an observation plan |
| --- | --- |
| `require-existing` | Default. Require all pins and read only the saved packets. |
| `prefer-existing` | Run only explicitly unpinned sources. A missing or damaged pinned file stops the report. |
| `observe-only` | Compare pinned facts with live results, including policy timestamps. Stop on drift and score live data on agreement. |
| `live` | Run an unpinned request. Add `--capture-observations` with a new private directory to share one attempt. |

[Runner](/connectors/runner/reference/) supports portable capture with
`ndjson`, `exit`, `tally`, `cargo-test`, `clippy` and a
[restricted Ruff SARIF command](/operators/observations/).
For other parsers, use a checked NDJSON adapter. The
[input planner](/data/plan/) reads a different file with `--input-plan`.

## Portable dataset

A `seikika.dataset/1` directory starts with the root manifest,
`dataset.json`. All three profiles support `report`. Of these profiles,
only a **complete snapshot** supports `assess brief` and `assess check`.

| Profile | Parts and selection |
| --- | --- |
| Records only | One `seikika.records/1` per selected user connector, including remote sources. Skip reserved and generated connectors. |
| Packets only | One original `seikika.observations/1` per selected connector. Supply the same trusted plan outside the dataset with `--dataset-plan FILE` on export and import. |
| [Complete snapshot](#complete-snapshot) | All selected records plus native values, assessments, public receipts and any local children |

The first two profiles cover one portal. They require at least one
selected connector and identify each source by connector name. Packets
must share a scope, issuer and state with the dataset. For mixed issuers,
use an [observation plan](#observation-plan) directly.

The CLI exports complete snapshots by default and packets with
`--dataset-plan`. An [independent producer](https://github.com/seikika/seikika/blob/main/examples/portable-datasets/v1.py)
can write a records-only dataset.

### Records-only example

This manifest contains only the inventory from the
[Payments exercise](/data/snapshots/). The exercise itself exports a
[complete snapshot](#complete-snapshot) with additional parts. The
timestamp below illustrates the encoding.

```json
{
  "format": "seikika.dataset/1",
  "id": "inventory-7",
  "scope": "org",
  "issuer": "ci",
  "portal": "payments",
  "state": {"scheme": "tree", "value": "demo"},
  "createdAt": 1797611298,
  "requires": [],
  "extensions": {},
  "parts": [{
    "type": "seikika.records/1",
    "source": "inventory",
    "sha256": "3cbba6e4282ef8e6852fdc82319cb4aeb0bd38aca7076446602f250747b98fbe"
  }]
}
```

All keys shown are required. The portal must match the local manifest.
`createdAt` is the start of capture in positive Unix seconds. Each
`(type, source)` pair occurs once. Store the bytes beside the root under
their digest plus `.ndjson` for records and native values or `.json` for
other parts. A part cannot select a path, URL or command.

The example directory contains two files.

- `dataset.json` lists the part digest. The reader needs an independently
  approved digest of this manifest for `--inputs-sha256`.
- `<sha256>.ndjson` contains the inventory. Its file name uses the full
  part digest above. The reader checks the file against that digest.

Each record follows this subset of the [connector protocol](/reference/connector-protocol/).
This example displays one line from Payments with whitespace added.

```json
{
  "type": "record",
  "kind": "service",
  "externalId": "service:db",
  "data": {"name": "db", "dependencies": [], "notes": "private-case"}
}
```

Each record requires the four fields shown. A record may also include
`observed_at`. Preserve its original UTC RFC 3339 time
ending in `Z`. Future times fail. Rows can arrive in any order and must
be unique by kind and external ID per connector. Only record rows are
valid. The operator checks the complete subject list, including a claim of
zero rows. Replay never reconciles deletions against a running portal.

### Complete snapshot

Only this profile adds `snapshot` to each manifest. It binds the following
values for that component.

| Fields | Meaning |
| --- | --- |
| `definition` | CLI digest of declarations, includes, package contents and review grants |
| `tree`, `fixtures`, `skip` | Two booleans and the exact ordered list of skipped connectors |
| `version`, `epoch` | Unsigned 64-bit input version and store epoch string. The epoch is null without a store. |

Include one of each of the following parts per portal with source `.`,
even when empty.

- `seikika.native/1` carries one row per entity and field. Include `entity`,
  `field`, `value`, `revision`, `author`, `at` and `reason`. The last three
  can be null. Stored revisions are positive unsigned 64-bit integers.
  Only fixtures allow zero. Local kind declarations control field authority.
- `seikika.assessments/1` contains `documents` with `path` and `document`,
  `quoteProblems` by local path and `qualifiedAssessors` by rubric.
  Paths are labels. Readers check documents, package participation and
  captured checks against local grants.
- `seikika.publications/1` contains `reports`, the accepted public receipts.
  Each has `source`, `binding`, `transportSha256`, `report`, `reportSha256`,
  `acceptedAt`, `confirmedAt`, `commit`, `resets` and `tokenExpires`.
  Retain the normalized JSON string and its digest separately from the
  transport digest. Times use Unix seconds. Commit and token expiry can
  be null. Replay checks the source, audience, time and expiry and removes
  action offers. Current publisher or portal identity checks need live data.

A tree adds a `seikika.dataset/1` part per local child. Its source is the
component key. Follow the full path from the approved root, even if portal
names repeat. One coordinated tree shares scope, issuer, ID, state,
capture time and selection.

For independent publishers, the reader checks a [local grant and a
publisher signature](/data/grants/) for every component, including the
root. Each publisher signs a detached attestation covering its component
digest and delivery terms. The reader controls grants and revocations.
The parent alone cannot authorize separate child identities.

### Export and replay options

See [Replay a portal tree](/data/snapshots/) for complete capture and
[Package earlier coverage and lint results](/data/snapshots/#package-earlier-coverage-and-lint-results)
for a packets-only export.

| Operation | Options |
| --- | --- |
| Write a new private directory | `--export-dataset`, `--dataset-issuer`, `--dataset-scope`, `--dataset-id` and `--input-state` |
| Read a directory | `--dataset`, `--inputs-sha256` of the exact `dataset.json`, `--input-state` and `--max-input-age` |
| Read missing parts remotely | Add a trusted [origin](/data/origins/) with `--dataset-origin` |
| Check independent publishers | Add local [grants](/data/grants/) with `--dataset-grants` |

Match the original selection, including `--tree` for a report on a tree.
An input state uses `SCHEME:VALUE`, up to 1024 UTF-8 bytes in total,
without controls and with a nonblank value. Compare it exactly. The age
limit is a positive number of seconds since capture began.

For planned
captures the CLI takes the earliest of capture start, reused cache entry
times and worker observation times. Exporting those inputs again preserves
their age. Packet reads also enforce the observation plan's age limit.

`assess brief` and `assess check` accept complete snapshots or private
checkpoints. Both validate the whole tree and use its root inputs and
captured reviews. They can also read a fully pinned observation plan with
`--observations-sha256` and `--observation-state`. That path uses local
reviews. In a brief's `observationTrace`, look for `inputBundleSha256`
for a complete capture or `planSha256` for a direct plan. The trace also
lists source records, field origins and criterion input hashes.
See [assessment briefs and queues](/operators/assessments/).

## Private checkpoint

`--capture-inputs FILE` writes a new file for one trusted operator.
`--replay-inputs FILE` requires `--inputs-sha256` of the entire file and
`--max-input-age`. Supply `--input-state` at both ends. This private
encoding depends on the CLI version. Recollect after a build change.

Both complete capture paths read assessments and run public report sources
even for JSON output. They can expose restricted fields. Keep raw files
separate from served directories. Invalid inputs stop evaluation with exit
2. Replay never runs a missing measurement or refreshes a publication.

## Store map

`--input-stores FILE` selects stores during complete capture or export.
It conflicts with `--fixtures`, `--skip` and `--dataset-plan`.
The trusted operator supplies a nonempty JSON object keyed by unique local
component paths. This example selects just the Payments child. For a
working map with the actual epoch and version of each database, see
[Capture a store in a private checkpoint](/data/snapshots/#capture-a-store-in-a-private-checkpoint).

```json
{
  "./payments": {
    "command": [
      "python3",
      "examples/federated-storage/adapters/sqlite_store.py",
      "payments.db"
    ],
    "epoch": "ledger-a",
    "version": 7
  }
}
```

Use `.` for the root. The command is an argument array relative to the
invocation directory. A mapped node reads all records and native values
from a [store adapter](https://github.com/seikika/seikika/blob/main/crates/seikika-store/src/exec.rs).
Other nodes collect in memory. The map stays on the capture host.
The report command has no direct connection to another process's memory
or a [deployed Postgres database](/operators/deploy/).

The reader checks the nonblank epoch and unsigned 64-bit version before
and after each snapshot. An adapter may initialize a database at startup.
Use read access to a consistent copy. The operator coordinates consistency
across stores and jobs. Restoring the same epoch and version can hide a
rollback.

## Encoding and limits

Use regular files in private directories without links or concurrent
writers. JSON uses UTF-8 and unique keys at every depth.

| File or operation | Limit |
| --- | --- |
| Observation packet | 32 MiB |
| Observation plan | 4 MiB |
| Dataset manifest | 4 MiB |
| Embedded report | 16 MiB |
| Entire dataset, including root and repeated references | 128 MiB and 4,096 reads |
| Private checkpoint | 128 MiB |
| Store map | 1 MiB |

Observation packets and plans allow up to 48 nested containers and no
byte order mark. Numbers must be decimal integers from −9007199254740991
through 9007199254740991. Negative zero, fractions and exponents are invalid.

Datasets allow up to 64 nested containers, finite binary64 decimals and
integers from −2⁶³ through 2⁶⁴−1. Packets inside a dataset retain their
stricter limits.

NDJSON uses one object per line, LF or CRLF, no blank lines and an optional
final newline. Zero bytes means zero rows. Embedded reviews and reports
reserve `$serde_json::private::RawValue`.

V1 state schemes are `git`, `tree`, `sql`, `image`, `window` and `publication`.
Scope, issuer, ID and extension names match the entire case-sensitive
pattern `[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}`. Observation portal, connector,
kind, attempt and procedure follow the same rule. Packet state values and
external IDs each use 1 through 1024 UTF-8 bytes without ASCII controls
or DEL.

## Compatibility and recovery

Within a scope and issuer, a dataset ID names one immutable export.
A retry preserves the original bytes, including whitespace. Quarantine
conflicting IDs. The controller tracks prior approvals and revocations
across calls. Never accept the files themselves as proof of authorization.

Packets and dataset manifests require an `extensions` object. Use `{}`
when there is no optional metadata. Extensions cannot change existing
meanings. Readers reject unsupported formats, types and requirements.
They also reject unknown fields
outside extensible objects and payloads. Keep `requires` empty for these
readers. Never remove a requirement to bypass an older reader.

The repository's [Rust coverage pilot](https://github.com/seikika/seikika/tree/main/examples/evidence-replay)
uses a separate private format. Use the [portable v1 profile](https://github.com/seikika/seikika/blob/main/experiments/evidence-contract/compatibility/profile.md)
and [dataset specification](https://github.com/seikika/seikika/blob/main/docs/design/portable-datasets.md)
for integrations. See [compatibility checks](/data/compatibility/) and
[recovery steps](/data/diagnose/) before replacing a reader.
