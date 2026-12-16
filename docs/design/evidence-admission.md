# Measure once and evaluate each policy independently

*Status: implemented for local and mixed collection, the self-portal CI pilot, and the
connector SDK. [Decision D01M9ZWZK2XX72EYER1X4DBZCXS](../decisions/D01M9ZWZK2XX72EYER1X4DBZCXS.md).*

This is about the box. Tool owners choose where to run their checks. Portal owners decide
which completed observations to trust. The box imports those observations into the same
store used by live connectors. A report, assessment queue and baseline gate each evaluate
the current policy. A new threshold can change a score without rerunning a test.

Try the [offline example](../../examples/evidence-replay/story.md) with simulated inputs
or [choose a collection mode](../../npm/site/src/content/docs/operators/evidence.md).

## Run the pilot locally

From a clean checkout with the [self-portal prerequisites](../../.seikika/README.md),
use a private directory outside the checkout. The Rust task alone runs the six
instrumented suites. The full task also collects Python and Node coverage, Ruff and the
shell package. Choose one task per attempt.

```sh
parent=$(mktemp -d)
mise run evidence:self "$parent/inputs"
# For just Rust, use mise run evidence:rust "$parent/inputs" in a new directory.
(
  export SEIKIKA_EVIDENCE_PLAN="$parent/inputs/plan.json"
  export SEIKIKA_EVIDENCE_SHA256="$(sha256sum "$SEIKIKA_EVIDENCE_PLAN" | cut -d' ' -f1)"
  export SEIKIKA_EVIDENCE_TRACE=1
  seikika report .seikika --skip runner,github-actions --tree -o web --out "$parent/web"
  seikika assess check .seikika --skip runner,github-actions --queue --run-manifest "$parent/run.json"
  seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json --ci
)
```

Use `--evidence-plan PATH` on a single report or assessment instead of exporting the
path. With no plan both commands retain their live defaults. Scope these variables to the
consumers. The CLI rejects a pin without a plan, conflicting fixtures, the local report
cache, revision comparison and a report that only prints the standard. Use a baseline to
compare decisions on one admitted input set. The gate still evaluates inventory coverage,
unknowns, holds and regressions.

The workflow runs the producer once. Its output pins the exact plan bytes independently of
the directory read by later steps. Stage, tree parity, assessment and the report action
receive that pin. Plain assessment listings can prune irrelevant sources. The queue reads
the full scope. The benchmark child retains its own collectors. Fixture reports run outside
the plan. The native checks that exercise different options, conformance checks, independent
reviews and the Pages workflow remain separate.

The publisher uses at most three concurrent collectors. It keeps the six native LCOV
files for diagnosis, checks the independent subject lists, checks tool versions before and
after each collection, and writes the plan last. A failure leaves no usable plan. Keep
the entire directory private. Raw traces include local paths and dependency sources.
Discard it after the job. The content pins cover the receipts used for scoring. The raw
LCOV files are diagnostic and cannot supply a score directly.

## Match the topology to the caller

| Caller | Who starts work | How observations enter the portal |
|---|---|---|
| Local development | CLI by default | Existing live resync. The optional local cache stays separate from protected CI. |
| Native CI or remote build | Existing build job | Publish a completed receipt. The consumer selects its digest, task, subject and roster. |
| Matrix or sharded run | Independent workers | List every required part in one source. A lost shard, overlapping subject or unexpected attempt fails the whole read. |
| Air-gapped report | No producer on the reader | Use `only` with staged files. Supply every selected connector, including implicit ones. |
| SaaS or warehouse | Authorized exporter | Use the provider's immutable window or cursor as the subject. Fetch every page through `Source::admit` or stage the export as files. |
| Served portal | Portal administrator or remote connector | Configure the read-only runner for staged files, or use connector-opened work and ordered HTTP delivery. |
| Federation | Each component owner | Select evidence by component path. The parent composes the usual scoped publications. A child report grants no permission to execute or read private inputs. |

Keep the scheduler, credentials, object storage and retention policy with the caller.
The CLI never interprets an artifact path as a URL or executable. A network adapter must
authorize the source, bound its responses, pin the exact bytes, check pagination and
recheck access on delivery. Keep different tenants, trust domains and source windows
separate. Respect revocation on retained copies.

## Version 1 contract

A consumer owns the plan. Here is a schematic example for one page of inventory. Replace
the digest with the lower-case SHA-256 of the exact receipt bytes and choose a current
observation time. Other selected connectors in this example stay live.

```json
{
  "format": "seikika-evidence-plan/v1",
  "mode": "mixed",
  "portal": "catalog",
  "sources": [{
    "component": ".",
    "connector": "inventory",
    "subject": "account-7/export-42",
    "task": "inventory-v3",
    "maxAgeSeconds": 900,
    "expected": {"service": ["service:api"]},
    "parts": [{
      "path": "export.json",
      "sha256": "<receipt digest>",
      "producer": "authorized-exporter",
      "attempt": "42-page-1"
    }]
  }]
}
```

```json
{
  "format": "seikika-evidence/v1",
  "status": "completed",
  "subject": "account-7/export-42",
  "task": "inventory-v3",
  "producer": "authorized-exporter",
  "attempt": "42-page-1",
  "observedAt": "2026-12-16T17:00:00Z",
  "records": [
    {"type": "record", "kind": "service", "externalId": "service:api", "data": {"name": "api"}}
  ]
}
```

- The plan is bounded to 4 MiB. Each source can supply up to 32 MiB across its parts.
  A staged part is a regular file next to the plan. The SDK can fetch bytes by an opaque
  trusted key. A digest proves integrity relative to the plan. Authenticate that plan
  independently before accepting work across trust boundaries. A producer-supplied
  digest beside its own data cannot establish trust.
- `.` names the root and `./service` names a component of the tree. One source owns a
  connector's entire snapshot in that component. Every declared kind must appear in
  `expected`. An explicit empty list is authoritative and can reconcile deletions.
  Derive those lists independently of findings. Never infer that a missing file passed.
- An optional plan-level `checkout` requires a clean Git checkout at that commit.
  The pilot uses the same revision as the subject and includes the toolchain and selection
  in the task digest. Git status excludes ignored files. Choose separate tasks for
  different platforms, build inputs, privileges, configurations and network scopes.
- A completed measurement can report failing tests or findings. Preserve those outcomes
  in the data. Cancelled jobs, broken parsers, incomplete pages and infrastructure errors
  must fail admission. The pilot stops on any failed coverage command.
- Use UTC timestamps with whole seconds. A row's optional `observed_at` survives loading
  and cannot be newer than its receipt. Missing row times inherit `observedAt`. The
  consumer checks freshness against its own clock. The pilot permits two hours within one
  job. This window is independent of live connector refresh schedules.
- Instead of `records`, a receipt can contain a `sarif` object with `kind`, `evaluated`
  (the full list of evaluated relative paths) and `report` (a SARIF 2.1.0 document).
  Each run must include its results. Failed invocations and findings outside the
  evaluated list invalidate the receipt. Clean paths get explicit zero counts.
  Exclude unexamined paths from the evaluated list and account for exclusions in the
  independent inventory. Use normalized records to preserve tool-specific fields.
- `mixed` requires every named input and runs the remaining in-image connectors normally.
  `only` also rejects missing selected connectors, remote or command publication sources
  and unpinned local publications. It suppresses tool probes and publisher claims.
  Git verification still runs if requested. Load trusted portal configurations and local
  assessment files. This mode controls collection and does not sandbox manifest loading.

## Hosted delivery and diagnostics

Use `package: builtin:runner` and `runtime: in-image` for host-side binding checks,
cache exclusion and action guards. Custom binaries and remote connectors own their
binding and freshness checks. The built-in runner can take a single source object in `config.evidence`, its matching
`config.name` and a staging directory in `config.root`. Omit `jobs`. The runner validates
all parts before emitting the first record and closes each requested kind. It advertises
resync only. Fresh action verification needs a live source.
The CLI and server check the target's contributing records by default. If you
specify `expect.refresh`, the check uses that list. Include every live source
needed to verify the postcondition.

For a remote exporter, register through `sdk::push_numbered` with a stable connector
instance and batch number one. Require both `open` and `batch_sequence` in the welcome.
Use `Source::validate_binding` to check the configured connector name and kinds.
Call `Source::opened` with the authorized kinds and the storage reader. It creates one
complete command batch with a source digest in the reason. Persist the batch and number
before sending. Use that same instance, number and batch on a lost response. The server
refuses gaps and ignores consumed numbers. A rejected invalid batch also consumes its
number. A duplicate response by itself cannot establish that the original read succeeded.
Check the command status before advancing an external checkpoint.

Check the size of the encoded request before upload. The default HTTP body
limit on `/v1/ingest` is 2 MiB, including envelopes. The 32 MiB admission limit
applies to local input bytes. For larger populations, partition ownership into
separate complete connector snapshots. Do not split one resync into partial snapshots.

Sequence numbers belong to the existing connector session. Serialize delivery per stream,
assign numbers in source order, and store the mapping from provider attempt to batch in
the exporter. A changed observation needs a new attempt even for identical values. After
a restart, reconcile the last accepted generation before resuming. There is no new durable
multi-tenant inbox, raw artifact store or cross-workflow trust service in this change.

JSON reports, verdict files, tree snapshots and assessment run manifests carry plan and manifest
digests when a plan is in use. The assessment manifest also records the inputs, assessment
files and output digests. Trace events on stderr identify acquisitions and runner jobs,
elapsed time, outcome and counts without printing arguments or payloads. An execution event
is a native tool invocation. An acquisition event can cover many such invocations.
Compare consumers by plan digest and compare scores under matching policies and side
inputs. Re-evaluation uses current decision files and time.

## Sources

- [Admission and transport interface](../../crates/seikika-connect/src/evidence.rs)
- [CLI plan binding](../../crates/seikika-cli/src/report/evidence.rs) and [tree traversal](../../crates/seikika-cli/src/report/tree.rs)
- [Publisher](../../scripts/self_evidence.py), [Rust measurement](../../scripts/rust_coverage.py) and [CI wiring](../../.github/workflows/ci.yml)
- [SDK](../../crates/seikika-connect/src/sdk.rs) and [ordered delivery decision](../decisions/D01M939Q54YMW25S35NCQ97VXP5.md)
