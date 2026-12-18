# Portable datasets, version 1

**Status — Supported for trusted offline reads from CLI 0.14.0.** The
[dataset decision](../decisions/D01MA3Z6KGVYKDSGGEX0YFN07RV.md) covers the
bytes the box exchanges. See the [0.14.0 example](https://github.com/seikika/seikika/tree/v0.14.0/examples/portable-datasets)
and the [separate requirements for collection and delivery](data-maintenance.md).

A Python inventory job can send records to Seikika and SQLite. A report job
can also collect a portal tree once for several report and assessment jobs.
Run the [worked example](../../examples/portable-datasets/README.md).
The public format describes how to interpret bytes. **Keep the files private.**
They can contain raw fields, review documents and confidential source data.

## Approve a read

The following instructions cover a single operator. The 0.14.0 reader
uses files staged in a private directory. Later builds can
[plan collection](input-planner.md), [delegate to workers](../../examples/input-workers/README.md),
[retrieve a remote copy](dataset-transport.md) or
[check publisher signatures against local grants](dataset-trust.md).
Never give restricted inputs to a reader that cannot enforce the required policy.

One operator controls the collection and the readers. Before import, verify
the job, issuer, scope, complete inventory, data types, source freshness and
permission to share each component. A trusted controller approves the exact
SHA-256 of `dataset.json` and supplies it separately with the expected state
and maximum age. That approval covers **every part and descendant**, including
the choice of profile and any raw child report. Never take a pin or an
observation plan from the files you are checking. A digest alone establishes
neither provenance nor completeness.

The reader loads local portal definitions, sources, decisions and policies.
It verifies the entire selection before deriving entities, relations and
scores. A failure stops evaluation with exit 2. There is no fallback to a
live job, permission to issue commands, publication refresh, inventory
replacement or hosted write. A rule can still fail on valid data.

## Write a manifest

Use a private, stable directory. Its entry point is `dataset.json`. This
example shows the shape. Replace the digest and time with real values.
The [independent Python producer](../../examples/portable-datasets/v1.py)
writes a complete example.

```json
{
  "format": "seikika.dataset/1",
  "id": "inventory-42",
  "scope": "payments",
  "issuer": "ci",
  "portal": "payments",
  "state": {"scheme": "git", "value": "abc"},
  "createdAt": 1800000000,
  "requires": [],
  "extensions": {},
  "parts": [
    {
      "type": "seikika.records/1",
      "source": "inventory",
      "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    }
  ]
}
```

All shown keys are required. Only a complete export adds `snapshot`.
The portal name must match the local manifest. The scope, issuer, ID and
extension names match `[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}` in full.
The CLI accepts `SCHEME:VALUE` up to 1,024 UTF-8 bytes without control
characters. The scheme is git, tree, sql, image, window or publication.
The value must contain a non-space character. Compare state exactly.

Use positive integer Unix seconds for `createdAt`, the start of collection.
Readers reject future captures and ages above the operator's limit.
Repackaging observations leaves their original clocks and age checks intact.
The dataset clock alone says nothing about the age of a row or review.

Each part has a unique pair of type and source. Hash the exact file bytes
with SHA-256 and write the lowercase hex digest. Use that digest followed
by `.ndjson` for records and native values or `.json` for every other type.
All files, including child manifests, live in the same directory. Repeated
references may share one file. Readers follow only planned references.
A part cannot name a path or URL.

Use regular files without links. Keep writers away during reads. The CLI
accepts at most 4 MiB per manifest and 128 MiB across 4,096 file reads,
including the root and repeated references. The operator owns retention.
Keep inputs outside all served directories and separate from report outputs.

## Choose a profile

| Contents | Who supplies the inputs | Reader checks |
| --- | --- | --- |
| Records only | Independent connector producer | One part per selected user connector and declared record kinds |
| Observations only | Measurement job with a separate local plan | Original v1 packet pins, identities, field types, expected subjects and clocks |
| Complete snapshot | Authorized portal operator | All selected connectors, local declarations, native revisions, reviews, public receipts and component paths |

### Connector records

Use one `seikika.records/1` part per selected connector. Its source is the
connector name. A record carries the stored subset of the
[connector protocol](../../crates/seikika-model/schema/). For example,

```json
{"type":"record","kind":"service","externalId":"service:api","data":{"name":"api","tier":1}}
```

The only optional row key is `observed_at`, a UTC RFC 3339 string ending in
`Z`. Keep original row clocks. Future times fail. The `data` member is an
object. Keys within a connector are unique on kind and external ID. Rows
can arrive in any order. Neither deletes nor control frames are valid.

An independent dataset needs at least one selected user connector. Skip
reserved and built-in sources explicitly, including generated federation
sources. A remote connector can supply records without a running adapter.
The reader checks the connector roster and structure. The controller must
verify the expected subjects and completeness, including an empty result.
This mode supplies no native writes, assessment queue or child publications.

### Original observations

The CLI can package an existing pinned [v1 plan's packets](../../experiments/evidence-contract/compatibility/profile.md)
without running any jobs. Use one issuer for all selected sources. Keep
mixed-issuer plans on the existing observation path. Provide the trusted plan outside the dataset
through `--dataset-plan FILE` at both ends. Each `seikika.observations/1`
part retains the original bytes, issuer, scope and source state. Its source
is the connector name. The plan controls the expected fields, subject roster,
definition, pins and timestamp policy. Preserve the plan separately to
reproduce a verdict. Do not mix packet and generic record parts.

For example, take an existing trusted plan with its original packets beside
it. In Bash, set `ID` to a fresh export ID. Set `ISSUER`, `SCOPE`, `STATE`
and `SKIP` to match that plan and the local source selection. Set `PLAN` to
the trusted plan path and `DIR` to a new private directory.

```bash
common=(.seikika --input-state "$STATE" --skip "$SKIP" --dataset-plan "$PLAN")
identity=(--dataset-id "$ID" --dataset-issuer "$ISSUER" --dataset-scope "$SCOPE")
seikika report "${common[@]}" --export-dataset "$DIR" "${identity[@]}"
```

On the reader, use the separately trusted plan and approved root digest
`PIN`. The plan can apply a shorter age limit than the following hour.

```bash
seikika report "${common[@]}" --dataset "$DIR" --inputs-sha256 "$PIN" --max-input-age 3600
```

Older observation readers can still use a trusted plan alongside the
original digest-named packets. They need no knowledge of this manifest.

### Complete portal snapshots

The CLI adds a `snapshot` object with these required members.

| Member | Meaning |
| --- | --- |
| `definition` | Lowercase SHA-256 of the component's portal declarations, packages and review grants |
| `tree`, `fixtures`, `skip` | Two booleans and the exact ordered list of skipped source names |
| `version`, `epoch` | Unsigned 64-bit input version and a store epoch string, or null for the epoch without a store |

Every component has the selected records and exactly one of each of the
following three parts with source `.`. Include empty inventories explicitly.

- `seikika.native/1` has one row per unique entity and field. Require
  `entity`, `field`, `value`, `revision`, `author`, `at` and `reason`.
  The last three are nullable strings. Store revisions are positive unsigned
  64-bit integers. Only fixtures may have revision zero. A connector-only
  capture cannot supply native values.
- `seikika.assessments/1` has `documents` entries with `path` and `document`,
  `quoteProblems` mapping local paths to lists of diagnostics and
  `qualifiedAssessors` mapping rubrics to lists of assessor IDs.
  Paths are labels. The reader validates documents, opted-in packages and
  captured checks against local grants. A normal collection also checks
  reserved assessment rows when that connector ran.
- `seikika.publications/1` has a `reports` array of accepted public receipts.
  Each carries `source`, `binding`, `transportSha256`, `report`, `reportSha256`,
  `acceptedAt`, `confirmedAt`, `commit`, `resets` and `tokenExpires`.
  Preserve the normalized report as a JSON string, its exact digest and
  the original transport digest separately. Each embedded report has a
  16 MiB limit. The clocks are Unix seconds.
  Commit and token expiry can be null. The reader checks local source
  bindings, audience, receipt times, expiry and freshness. Replay strips
  action offers. Use live collection for publisher or portal identity checks.

For each component in a tree, add a `seikika.dataset/1` part whose source
is the local component key. Its digest pins the child manifest. Repeat at
each level. One coordinated export shares a scope, issuer, ID, state,
capture start and selection. The root digest and full component path identify
each child even when portal names repeat. A controller must coordinate a
consistent read across stores, jobs and reviews. There is no global
transaction. Independent issuers cannot delegate authority through a child.

The [definition calculation](../../crates/seikika-cli/src/report/bundle.rs)
hashes compact UTF-8 JSON of three ordered lists. They contain declaration
name and byte-digest pairs, package content hashes and granted review keys.
Package labels without local files use a null digest. The
[receipt binding](../../crates/seikika-api/src/report/publications/freeze.rs)
hashes the compact source key and configuration pair. Treat these as opaque
operator-generated pins. Retain the [original binding examples](../../crates/seikika-cli/tests/dataset_tree.rs)
when changing either implementation. A new calculation needs a new profile.

## Evolve the format

Use UTF-8 JSON with unique keys, up to 64 container levels, finite binary64
decimals and integers from −2⁶³ through 2⁶⁴−1. NDJSON has one object per
line, LF or CRLF separators, an optional final newline and no blank lines.
Zero bytes means zero rows. Existing packets retain their stricter v1 limits.
Embedded reviews and reports reject the reserved JSON field
`$serde_json::private::RawValue` to avoid ambiguous decoding.

Preserve original bytes on relay. Within a scope and issuer, each root ID
names one immutable export. Retries keep the digest. Controllers must reject
different bytes under the same ID and retain their own history. The offline
reader keeps no global ledger.

Readers ignore optional metadata under `extensions`. It cannot affect an
existing field's meaning. A new semantic dependency must appear in
`requires` or use a new format. This reader supports an empty requirements
list. Reject unknown fields outside extension and payload objects, unsupported
types, versions or requirements anywhere in the tree. Never strip a
requirement for an older reader.

Keep v1 readable throughout the supporting CLI major line, including 0.x.
Preserve meanings and defaults. Announce retirement at least two minor
releases ahead. Verify offline migration and rollback before removal.
The [retirement decision](../decisions/D01MA5AXGH33H3HV6SXA4EH1J9T.md)
also requires distinct binaries for the [release checks](data-maintenance.md#before-a-release).

To roll back, withdraw the digest and use authorized live collection or
the retained observation plan and packets. The
[private checkpoint](evidence-contract.md#reuse-a-private-portal-tree)
remains available for same-build jobs.

## Sources

- [Dataset manifest reader and writer](../../crates/seikika-cli/src/report/bundle/dataset/wire.rs)
- [Connector, native, review and publication profiles](../../crates/seikika-cli/src/report/bundle/dataset/profiles.rs)
- [Observation compatibility cases](../../crates/seikika-cli/tests/dataset_observations.rs)
- [Independent reader and verification record](../research-log/2026-12-18-portable-datasets.md)
