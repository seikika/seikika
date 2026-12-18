---
date: 2026-12-18
---

# Data closure

The [self-portal comparison](2026-12-18-data-cost.md) found one Rust
coverage capture per job serving the three common consumers. Five reports
on the SQLite fixture issued one inventory query with sharing and five
without. Both checks preserve independent scoring decisions. Neither
establishes customer savings.

## Review scope

Start with the first-parent merges through
[the guide collection](https://github.com/seikika/seikika/pull/751).
Compare each family with its decision, test and released capability.
Investigate released reader boundaries first because downstream producers
cannot repair an incompatible reader. Next check repeat execution, recovery
and the lifetime of the trials. The [maintenance inventory](../design/data-maintenance.md)
records the owners and retirement conditions. This review used Linux
on `8b2e3459` and then `8bd24da3` with the closure changes.

| Work | Evidence and remaining boundary |
| --- | --- |
| [Private pilot](https://github.com/seikika/seikika/pull/708), [CI comparison](https://github.com/seikika/seikika/pull/716) and [upgrade trials](https://github.com/seikika/seikika/pull/718) | Compare six jobs in the cost record. Retain independent Pages collection. The shadow comparison cannot authorize publication. |
| [Capture](https://github.com/seikika/seikika/pull/719), [SQL recovery](https://github.com/seikika/seikika/pull/720), [v1 packets](https://github.com/seikika/seikika/pull/721) and [assessments](https://github.com/seikika/seikika/pull/726) | Retain the actual 0.13 packet reader. The controller owns its plan. A score or a missing assessment cannot stand in for an approval. |
| [Private trees](https://github.com/seikika/seikika/pull/738) and [public datasets](https://github.com/seikika/seikika/pull/741) | The 0.14 reader exchanges public datasets. Private checkpoints still require the same build. |
| [Planner](https://github.com/seikika/seikika/pull/743), [origins](https://github.com/seikika/seikika/pull/744), [grants](https://github.com/seikika/seikika/pull/745), [refresh](https://github.com/seikika/seikika/pull/746) and [workers](https://github.com/seikika/seikika/pull/748) | The [recovery record](2026-12-18-data-recovery.md) covers real local object storage, denial, interruption, rotation and restore. Hosted IAM, remote cancellation and production backup retention require operator evidence. |
| [Guides](2026-12-18-distributed-data-guides.md) and [release account](https://github.com/seikika/seikika/pull/754) | Check source and installed CLIs separately. Record actual deployed bytes in the [release procedure](../RELEASING.md#verify-the-portable-data-handoff). |

## What passed locally

- Ran `node --use-env-proxy scripts/retrospectives/status.mts 739`.
  Crates, distribution, npm and Pages all reported verified for
  `c9e0bbbba115`. Installed the 0.14 release with checksum verification.
  The Stable inventory identified that revision and included Runner.
- Repeated the [local matrix](../design/data-maintenance.md#before-a-release)
  with the verified 0.13 and 0.14 releases and the development build. The
  executable digest prefixes were `4318c5f4`, `95548f40` and `6c803f45`.
  The last two both reported 0.14.0. Both directions preserved the
  historical fixtures and packets and agreed with SQLite. Unsupported
  requirements and the wrong state stopped before scoring. A subsequent
  supported input still worked.
- Built Stable and Next with the 0.14 inventory. The local check found all
  18 guides under Next. The Stable smoke tests exercised the installed CLI.
  At review time [0.15](https://github.com/seikika/seikika/pull/750)
  still awaited release. Check its live delivery separately. A release
  label on a development build cannot establish publication.
- The [Pages run after the merges](https://github.com/seikika/seikika/actions/runs/50374815595/job/155410882324)
  stopped before publishing. The assessment rule from
  [PR 752](https://github.com/seikika/seikika/pull/752) found no CI job
  bound to `docs-input-journey`. Next returned HTTP 404. Bind both commands
  in the [testing contract](../../.seikika/testing/contracts.yaml).
  I ran the build and the simulator suite. Chromium agreed with SQLite,
  and the action playground matched 70 histories at 556 checkpoints.
  A fresh deployment must still serve the approved files.
- Independent review reproduced a successful delivery time after a failed
  guide check. The corrected [ledger controls](../../scripts/retrospectives/pilot.test.mts)
  reject missing, failed and duplicate verification jobs while preserving
  historical deploy records. A second reviewer repeated the SQL and S3
  checks and called for protection against losing the shared input pin.
  The [workflow test](../../scripts/test_data_release.py) now checks all
  four consumers against the same producer.

A real user study and independently operated deployments remain outside
these tests. Preserve the smallest sanitized failing case alongside a
working control when field reports contradict an example. Reopen the
[relevant ownership decision](../design/data-maintenance.md#maintain-or-retire-a-check)
before widening access or changing a default.
