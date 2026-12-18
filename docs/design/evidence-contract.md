# When can one measurement serve several evaluations?

**Status — [Supported from 0.13.0](../decisions/D01MA2HE135BKQ76GT8Q2Q7FKBG.md).**
The box accepts [version 1 observation files and plans](../../experiments/evidence-contract/compatibility/profile.md)
for opt-in [offline reports](./evidence-admission.md#opt-in-report-observations).
One operator can share the measurements with [assessment reviewers](decision-assessors.md).
CLI 0.14.0 added [dataset v1](portable-datasets.md) for independent producers
and offline portal trees. See the [operator guide](../../npm/site/src/content/docs/operators/observations.md)
and [support boundaries](data-maintenance.md). The delivery trials below
grant no authority to admit hosted writes or change stored inventory.

The box needs to distinguish **what ran**, **what arrived** and **what policy decided**.
For example, one Rust coverage run can supply a staging report, an assessment queue
and a gate. A retry, a second consumer and a repackaged export all leave the number
of observations unchanged. A fresh run can produce exactly the same bytes and still
be a separate observation. Neither case establishes statistical independence.

## Divide the responsibilities

1. A trusted controller selects the scope, task, revision or source window, authorized
   producers and expected inventory. It obtains the inventory independently of findings.
   A scheduler can dispatch work, subscribe to it or ask for existing evidence.
2. A producer records the measurement identity, inputs, time, completion and values.
   Successful execution can report zero coverage. Silence never proves success.
   Include the effective toolchain, options, environment, platform, input tree,
   normalization and access scope in a reproducible task definition. Exclude secrets.
3. A delivery binds those facts to a particular destination, request and generation.
   A reader verifies authority, freshness, compatibility and completeness before any
   state changes. Transport can use files, queues or a service.
4. Each evaluator applies its own current rules. Preserve links from the verdict to
   the exact inputs and policy. A cached verdict cannot attest a new action.

The [executable draft](../../experiments/evidence-contract/README.md) tests delivery
and admission. It models task identity with an opaque digest. It does not verify how
a remote worker built that digest or that a signer ran a tool honestly.

## Reuse a private portal tree

The [private checkpoint decision](../decisions/D01MA3NWJJEG1SGCNRK8FSGHAX5.md)
lets one operator capture a set of inputs and evaluate it several times
with the same build. The box has supported this private handoff since 0.14.0.
Use public observations or datasets between builds. Keep any checkpoint,
including its review documents, outside the served tree.

| Input | What capture keeps | What runs at evaluation |
| --- | --- | --- |
| Local connector or fixture | Ordered records, original timestamps and any fixture native values | Local mapping, field precedence, calculations and relations |
| Store adapter | Snapshot version, epoch, records from push and pull sources and native revisions | The same derivation, without a store connection |
| Assessment | Local, shared and opted-in package documents, quote checks and calibration | Brief, queue and review validation |
| Local component | A separate entry for each full component path | Composition over the validated tree |
| Public report source | The accepted child report and its original receipt | Source binding, freshness and public projection |

### Choose the store for each component

On a trusted capture host, pass `--input-stores stores.json` alongside
`--capture-inputs`. The operator writes the map. Each key names a component
path in the local plan. Use `.` for the root and `./payments` for its child.
Each selected store supplies that node's complete record and native snapshot.
Other nodes run their in-image connectors. Use a store for push-only records
or explicitly skip the remote connector in a collection without stores.

For example, a controller that already verified epoch `ledger-a` and
version 7 could select a child in a tree with this map. Replace the example
values and adapter arguments with the ones for the intended store.

```json
{
  "./payments": {
    "command": ["python3", "examples/federated-storage/adapters/sqlite_store.py", "payments.db"],
    "epoch": "ledger-a",
    "version": 7
  }
}
```

Commands use the invocation directory. The [store protocol](../../crates/seikika-store/src/exec.rs)
reader requests the epoch and version on both sides of one snapshot.
It sends no mutations. A trusted adapter may have its own startup behavior.
Isolate it and give it read access to a consistent copy. The bundle omits
the command map. An epoch check cannot detect rollback to an identical
epoch and version. Keep trusted grants and the expected digest outside
the checkpoint. A controller must coordinate a consistent cut across
stores, connector jobs and reviews. This command cannot create a global
transaction across them.

### Check before sharing

The operator supplies the expected state and SHA-256 out of band. The
reader checks the exact private encoding, CLI version, capture age, source
selection and complete local component plan before evaluation. It binds
manifest files, includes, package contents and review grants. Use identical
declarations on a different worker. Recollect after an edit or upgrade.
A capture has a 128 MiB limit. It can contain raw confidential data.
Keep current policy files, coverage inventories, holds and comparison
baselines under the reader's control.

The age bound starts before collection. Check each source's completeness
and original measurement age independently. A store may retain historical
native values. Local kind declarations still decide which fields they can
supply. A current receipt alone cannot establish current data. Sources
requiring identity verification need a live path. Replay cannot refresh
publications, invoke a store adapter, or confirm a publisher's current
authority. To roll back, withdraw the digest and rerun the ordinary live
report. Keep the [worked example](../../examples/portable-observations/federation.py)
and [verification record](../research-log/2026-12-18-private-input-bundles.md)
with the change.

## Candidate invariants

These are experiments in the [delivery lab](../../experiments/evidence-contract/README.md).
The released file readers do not negotiate draft minors, run a delivery ledger
or accept deletes.

| Concern | Rule exercised in the trial |
| --- | --- |
| Address | Match tenant, portal, component, connector, upstream account and record kind. Match the authorized producer key and operation for every part. |
| Identity | A producer measurement ID within an address identifies one immutable set of observations. A delivery ID identifies one publication. A generation orders publications within the address. |
| Compatibility | Choose the highest draft minor all parties offer. Bind the choice into the signed intent. Reject unknown requirements and lossy decoding. Preserve opaque extensions on the original bytes. |
| Completeness | Receive each planned part and each subject exactly once. Capture time and row times must both be fresh. Even an empty snapshot has a clock. |
| Ordering | Deltas keep the current task and subject and require a readable history. Reject older values and stale writers. A full checkpoint can resume a blocked stream. |
| Authority | Observation appends history. Upsert changes selected IDs. A snapshot replaces one inventory. Delete names tombstones. Every removal must match the controller's exact approved set, including a drop to zero. |
| Recovery | Atomically store one publication and its deduplication entries. Recheck grants and age for active inputs. Recover through a higher generation. A retry cannot advance the head. |

## Evidence by topology

| Path | What we exercised | What would change the decision |
| --- | --- | --- |
| Local and CI | The debug pilot shares five sources. A Python encoder and Node reader exchange actual Rust percentages and per-crate observation times. | Drift from live rows, scores, findings or decisions under a pinned checkout blocks rollout. |
| Remote jobs | Two keys deliver shards out of order. Missing parts and conflicting retries fail. | Exercise real workers, cancellation, redelivery after loss of acknowledgement and independently managed keys. |
| Federation | A simulated child can append observations without permission to replace the parent inventory. | Test real export consent, audience filtering, delegated key rotation and revocation through a second operator. |
| SaaS and streaming | A simulated paginated adapter checks cursor, window, account and an independent roster. Deltas use ordered generations. | Prove provider-specific consistency, pagination, rate limiting, late data and atomic cursor recovery. With no trustworthy inventory, permit observations only. |

## Readiness evidence

The [rehearsal](../../experiments/evidence-contract/README.md) now includes an
interactive replay of 14 topologies, an independent state model, concurrent
processes and a [Seikika scorecard](../../experiments/evidence-contract/portal/seikika.yaml).
The [trial record](../research-log/2026-12-16-evidence-topology-and-conformance.md)
distinguishes observed inputs from simulated providers. Four independently
written readers and five producers exercised the same portable subset. The
reader and writer implementations share a repository and release process.

Three test minors exercise selection, rejection and fallback. Draft 0.2 orders
extension keys lexically and uses a fixed packet and row layout. The earlier
experimental reader remains permissive on legacy compact JSON for minors 0
and 1. Independent clients use the [stricter profile](../../experiments/evidence-contract/profile.md)
across all three minors. This test agreement does not promise public compatibility.

## Which commitments can be separated?

The [comparison](../../experiments/evidence-contract/alternatives/README.md)
isolates immutable observations from delivery, replacement and policy. Four
agent-written implementations exchange the same facts with their own readers.
The [standards review](../../experiments/evidence-contract/alternatives/standards.md)
maps each choice to existing formats. Retain the following distinctions in a
future proposal.

| Commitment | What the experiment establishes | What still blocks a freeze |
| --- | --- | --- |
| Observation | Within a scope, stable issuer and event identity distinguish retry from a new event. A corrected derivation can preserve the original judgment. | Independent implementations of the same typed profile, agreed time and procedure semantics, and stable links from derived facts to executions |
| Native replay | A retained export permits a second calculation. A typed read can outlive a detached original. | Consent, access, retention, erasure and availability across upgrades |
| Signed claims | A pinned key authenticates a statement. A producer and a parser can each turn a 76% result into a false pass. | Enrollment, scope and review of both the measurement and the transformation |
| Delivery | [Two local sites](../../experiments/evidence-contract/sites/README.md) recover signed scalar receipts over different transports and stores. Revocation survives a newly signed retry. | Independently operated sites, production recovery and comparison with live policy |
| Inventory changes | The older draft models explicit removal grants. The smaller journal exposes observation only. | Separate designs and authorization reviews for every mutation |

The [qualification report](../../experiments/evidence-contract/alternatives/qualifications.mjs)
keeps six dimensions for each of the four exercised commitments. The
[trial record](../research-log/2026-12-17-evidence-contract-alternatives.md)
explains how to reproduce the disagreements. The report has no overall
release score. A positive result on delivery cannot qualify a format or
approve an inventory operation.

## How do we compare real workflows?

The [typed observation candidate](../../experiments/evidence-contract/candidate/README.md)
narrows the first commitment to immutable, scoped events. Independent Go
and Python programs implement the same two coverage and findings schemas.
The newer version can distinguish incomplete scans from complete scans with
zero findings. Readers restricted to the old schema reject the upgrade
without losing the next supported event. Both programs ship in this checkout.

In the opt-in maintainer trial, CI verifies the existing Rust collector
against an independent interpretation of its native traces. A second job
checks those six observations against live Pages decisions for the same
merge checkout. This is an independent collection under one administration.
Neither workflow can substitute imported facts for its authoritative inputs.
The [trial notes](../research-log/2026-12-17-typed-observation-candidate.md)
record which failures were exercised and what still needs deployment evidence.

## What must survive an upgrade?

The [portable profile](../../experiments/evidence-contract/compatibility/profile.md)
describes one connector measurement using an explicit source state. The
[compatibility suite](../../experiments/evidence-contract/compatibility.test.mjs)
rebuilds a pinned v1 reader, tests a prospective reader and routes original
bytes through both. A state can identify a SQL snapshot or effective tree.
Only an operator can establish that a particular snapshot is reproducible.
A later cursor or a query with the same text is insufficient.

The matrix covers a prior reader, a simulated future and a return to v1.
These are separately built programs in one repository. Preserve each
released reader and verify against its actual distribution too. Before
retirement, support overlapping representations, rehearse an offline
migration, verify rollback and announce the compatibility window specified
in the profile. Retain the original packet for the authorized lifetime.
Do not produce a weaker assertion by deleting an unfamiliar requirement.

## Release decision

Support the packet format and local plan reader independently of transport.
The [example](../../examples/portable-observations/README.md) uses two existing
exports. The [SQL rehearsal](../../experiments/evidence-contract/operation.py)
tests an independent snapshot producer, restored state and three portal levels
under one administrator. An older middle portal consumes an ordinary report.
It never needs to read an observation. Keep each reader's active grant,
expected state and identity history outside the restored source.

### Before opening hosted admission

Keep remote writes, replacement, deletion and cross-operator authorization
disabled. Evaluate each operation separately against the following criteria.

1. **Interoperability.** Publish positive and negative vectors for typed records and
   native provenance. Have two independently maintained implementations read and
   write them across adjacent releases. Require exact agreement on rejection,
   preservation of observations, unsupported features and downgrade behavior.
2. **Shadow evaluation.** Run read-only comparisons beside live collection in at
   least two independently operated environments with different transports.
   Account for every changed row and verdict, including missing and stale data.
   Count actual executions, elapsed time, storage and retries. Stop on unexplained drift.
3. **Trust and privacy.** Review issuer enrollment, least privilege, revocation,
   reader authorization, data minimization, retention and erasure with operators.
   Demonstrate that compromise of one source cannot authorize another scope.
4. **Operational recovery.** Rehearse interrupted imports, backup restore, lost
   checkpoints, concurrent writers and invalidation of downstream decisions on
   the intended backend at the agreed load. Require no partial publication or
   unintended deletion. Confirm the previous reader can resume safely.
5. **Canary.** Enable only opt-in observations for a named scope. Keep live checks
   authoritative during comparison. Disable admission on mismatch, quarantine the
   affected deliveries, rerun live policy and identify every affected decision.
   Require separate approval and a restore rehearsal before allowing removals.

The local suite cannot establish independent operational control. Record
that evidence and the recovery decision before widening the trust boundary.

## Sources

- [Pilot decision](../decisions/D01M9ZWZK2XX72EYER1X4DBZCXS.md) and [component scope](./component-portals.md)
- [Verification code](../../experiments/evidence-contract/wire.mjs) and [transaction model](../../experiments/evidence-contract/admission.mjs)
- [Results and limitations](../research-log/2026-12-16-evidence-contract-compatibility-and-recovery.md)
