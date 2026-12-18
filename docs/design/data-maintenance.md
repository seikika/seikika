# Maintain portable inputs across releases

**Status — Adopted for the maintainer SDLC.** The box supports three
public v1 formats for portable inputs. Release maintainers must keep all
three readable across upgrades. Readers still need current authorization.

## Choose a handoff

| Need | First CLI or required capability | What can cross the boundary |
| --- | --- | --- |
| Reuse a measurement for reports and [assessments](decision-assessors.md) | 0.13.0 | A producer writes [`seikika.observations/1`](../../experiments/evidence-contract/compatibility/profile.md). A trusted operator supplies `seikika.plan/1` independently. The reader checks both and applies current policy. |
| Exchange a portal tree or supply records from Python or SQL | 0.14.0 | A [`seikika.dataset/1` manifest](portable-datasets.md) and pinned parts, including original observation files. Local definitions still determine kinds, mappings, relations and scores. |
| Move inputs between jobs on the same build | 0.14.0 | A [private checkpoint](evidence-contract.md#reuse-a-private-portal-tree) can include restricted records, native values and reviews. Recollect on upgrade. |
| Coordinate collectors | [`--input-plan`](input-planner.md), optionally `--input-workers` | The operator owns the plan, cache and workers. Check both builds. Exchange datasets between installations. |
| Read a remote or independently signed export | [`--dataset-origin`](dataset-transport.md) or [`--dataset-grants`](dataset-trust.md), or both | Keep the expected digest, issuer approvals and revocations separate from the download. Require a reader that can enforce every grant, even on cache hits. |
| Reuse calculation results within a server | [Verification log for the edited snapshot](../../npm/site/src/content/docs/data/refresh.md) | Only the current process retains computation results. Restart in `full` mode to discard them. |

The last three rows require features added after 0.14.0. Check the actual
[commands on each host](../../npm/site/src/content/docs/data/compatibility.md).
The [guide collection](../../npm/site/src/content/docs/data/index.mdx)
requires CLI 0.15.0 and Runner for Stable. A development build can report
the previous release number. Never infer a capability from that string alone.

## Before a release

1. **CLI maintainers** reproduce a change against both producer and reader.
   Keep the original bytes and expected decisions. When a case escapes,
   add a failing fixture and a healthy control. Review fixture changes
   explicitly with the reason, affected readers and expected outcomes.
2. **Release maintainers** run the [pinned release check](../../scripts/data_release.py)
   from a Linux checkout with the candidate built. The
   [matrix](../../scripts/data_compat.py) exchanges datasets both ways with
   0.14.0, exercises the Python reader and producer and returns original
   packets to 0.13.0. Keep these first readers when adding newer releases.
   A missing binary, a duplicate executable, different decisions or a
   required extension accepted by an unaware reader blocks approval.
3. **Site maintainers** verify [source examples](../../npm/site/scripts/data-guides.test.mjs),
   [installed tools](../../npm/site/scripts/build-docs-channels.mjs) and
   [the deployed editions](../../npm/site/scripts/data-deployment.mjs)
   separately. Record versions, archive digests, accepted and rejected
   cases and any unavailable checks in the [release review](../RELEASING.md#review-each-release).
4. **Operators** upgrade readers first. Check a stale revision, a revoked
   key on a warm cache and a restricted child before switching producers.
   On disagreement, withdraw the pin, quarantine the export and identify
   decisions made from it. Restore the last authorized read path or
   recollect live. Never restore old grants from the data backup.

For a local reproduction, start at the checkout root with Python 3.11
or newer, the built CLI and both verified releases in separate directories.
Set `PACKET_CLI` and `DATASET_CLI` to the absolute executable paths
for 0.13.0 and 0.14.0 respectively. The matrix prints three distinct
digests and a pass for each direction. It must also report refusal of
unsupported requirements and successful rollback.

```bash
python3 -B scripts/data_compat.py --observation-cli "$PACKET_CLI" \
  --dataset-cli "$DATASET_CLI" --candidate target/debug/seikika
```

The [observation and plan](../decisions/D01MA2HE135BKQ76GT8Q2Q7FKBG.md)
and [dataset](../decisions/D01MA5AXGH33H3HV6SXA4EH1J9T.md) decisions
require readability throughout the supporting CLI major line, including
0.x. Announce retirement at least two minor releases in advance. Before
removal, verify offline migration and rollback. A new reader must accept
supported historical inputs. An older one must reject unfamiliar mandatory
semantics. Never strip a requirement to force a downgrade.

## Maintain or retire a check

The inventory groups implementations by the decision they protect.
Start with the public readers above, then check authority and failure
paths before measuring savings. Compare changed paths against the [CLI tests](../../crates/seikika-cli/tests),
[experiment tree](../../experiments/evidence-contract) and
[guide coverage](site-standards.md#data-guides) on each change.

| Owner and implementation | Disposition and check | Reopen or retire when |
| --- | --- | --- |
| CI maintainers · [private Rust pilot](evidence-admission.md) | Keep the five coverage and lint captures inside one trusted job. [Isolation tests](../../crates/seikika-cli/tests/evidence.rs) must reject bad pins. | Replace only after matching rosters, times, attempts, all four consumer decisions and isolation. Remove producer and consumer settings together. |
| CI maintainers · [CI and Pages comparison](../../experiments/evidence-contract/candidate/README.md) | Keep the opt-in comparison read-only. Inspect both artifact checks and the six observations. A skipped comparison is inconclusive. | Rerun after changing a collector, reader, rule or workflow. Retire when a replacement compares independent captures and detects changed or missing artifacts. |
| CLI maintainers · [planner](../../crates/seikika-cli/tests/input_planner.rs), [workers](../../crates/seikika-cli/tests/input_workers.rs), [origins](../../crates/seikika-cli/tests/dataset_remote.rs) and [grants](../../crates/seikika-cli/tests/dataset_trust.rs) | Maintain opt-in controls. Test concurrent writers, stale replies, interrupted downloads and revocation. | Reopen on a second execution for one reusable task, a partial result or an unauthorized read. Discard private caches on incompatible changes. |
| Server maintainers · [incremental derivation](incremental-derivation.md) | Keep full recomputation as the reference. Verify scores and permissions against it before serving incremental results. | Return to full on drift. Recheck every new expression input, deletion and permission change. |
| Review maintainers · [package judgments](../../crates/seikika-cli/tests/package_evidence.rs) and [offline provider adapter](../../experiments/decision-assessors/adapter.test.mjs) | Keep provenance checks and local dissent. Provider choices remain advisory. | Retire a judgment only after [testing its replacement](decision-assessors.md#when-to-retire-a-judgment). Live inference needs a separate decision. |
| Format maintainers · [frozen Go and prospective Python readers](../../experiments/evidence-contract/compatibility.test.mjs), [Python dataset implementation](../../examples/portable-datasets/v1.py) | Keep independent implementations and original vectors. Check byte preservation and refusal followed by recovery. | Preserve the vectors through retirement. Reopen on any disagreement with a shipped reader. |
| Lab maintainers · [scalar clients](../../experiments/evidence-contract/conformance.mjs), [typed Go and Python clients](../../experiments/evidence-contract/candidate/README.md) and [four alternatives](../../experiments/evidence-contract/alternatives/README.md) | Keep native, normalized, attestation and hybrid comparisons as regression fixtures. A valid signature can cover a wrong percentage. Recalculating from the original should catch it. | Archive a draft when its distinctive counterexamples survive in another suite and no active rehearsal imports it. |
| Lab maintainers · [topologies and conformance](../../experiments/evidence-contract/README.md), [two sites](../../experiments/evidence-contract/sites/README.md) and [SQL restore](../../experiments/evidence-contract/operation.py) | Keep provider, enterprise, journal, state model and recovery simulations. The [scorecard](../../experiments/evidence-contract/portal/seikika.yaml) judges each claim separately. | Replace simulations with equivalent reproducible controls. [Hosted admission](evidence-contract.md#before-opening-hosted-admission) still needs independent operator evidence. |
| Site and CI maintainers · [interactive lab](../../experiments/evidence-contract/dashboard.html), [SQL example](../../examples/input-workers/lab.py), [browser simulator](../../npm/site/src/components/InputJourney.vue) and [cost checks](../../experiments/evidence-contract/cost.mjs) | Keep examples aligned with measured work. Five reports should use five live inventory queries or one shared query with equal scores. | Recheck on changed policies or counts. Retire a visualization only when the reader still has an accessible, tested way to verify the result. |

## Sources

- [Release history](../../CHANGELOG.md), [Stable capabilities](../../npm/site/src/lib/doc-availability.mjs) and [guide verification](../research-log/2026-12-18-distributed-data-guides.md).
- [Design comparison](../research-log/2026-12-17-evidence-contract-alternatives.md), [typed trial](../research-log/2026-12-17-typed-observation-candidate.md) and [topology results](../research-log/2026-12-16-evidence-topology-and-conformance.md).
- [Challenge a project requirement](../../.github/ISSUE_TEMPLATE/meta-standard-hearing.md) with a sanitized failing case and control. Keep private exports with the operator.
