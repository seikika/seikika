---
title: Producer and reader compatibility
description: Check the capabilities needed at each end of a data handoff. Find upgrade order, extension behavior and safe rollback options.
availability:
  requires: [distributed-inputs]
---

Use the [installation guide](/start/install/) to select a release or
a matching source build. Check both ends in Bash. A development build
can print the same version as a release and include extra commands.

```bash
seikika --version
seikika report --help | grep -E -- 'observations|collection|dataset|input'
seikika assess check --help | grep -E -- 'observations|dataset|input'
```

## Capability matrix

| Handoff | Producer | Reader |
| --- | --- | --- |
| [Observation v1](/data/formats/) | External interpreter or `--capture-observations` | `--observations` and trusted plan, available since 0.13 |
| Private checkpoint | `--capture-inputs` | `--replay-inputs` on the same build |
| [Dataset v1](/data/snapshots/) | Independent producer or `--export-dataset` | `--dataset` with the right profile and source types |
| [Local plan](/data/plan/) | `--input-plan`, optionally `--input-workers` | Same installation for cache reuse, dataset reader after export |
| [Remote bytes](/data/origins/) | Unchanged dataset and approved pin | `--dataset-origin` or stage exact files privately first |
| [Independent publishers](/data/grants/) | Detached component signatures | `--dataset-grants` and enforced local policy on every read |
| [Server refresh](/data/derivation/) | Same source snapshot | One server process, no wire change |

The [0.13 profile](https://github.com/seikika/seikika/tree/v0.13.0/examples/portable-observations)
predates complete datasets. The [0.14 source](https://github.com/seikika/seikika/tree/c9e0bbbb/examples/portable-datasets)
includes checkpoints and datasets. Planning, origins, grants, incremental
refresh and dispatch came later. Check the [CLI reference](/start/cli/)
for your edition. For a server, [verify the log entry](/data/refresh/)
for an edited snapshot. An older process may ignore the setting.

The planner, adapter configuration, grants, worker
messages and private cache layout are outside the public v1 formats.

## What happens with different generations?

| Change | Expected result |
| --- | --- |
| Historical v1 bytes, supported sources and current pins | A newer reader can process them if still fresh and authorized |
| Optional extension with no new semantics | An older v1 reader can ignore it and relay the original bytes |
| Unknown required feature or part type | The reader stops before scoring |
| Worker produces an ordinary in-image source | A compatible reader can replay its complete dataset without the worker |
| Worker supplies a remote push source without a store snapshot | Readers expecting a store for that source reject it |

Upgrade readers and policy enforcement first. Keep old producers while
you test historical data and a fixture for every new source type. Reject
a missing grant or revoked key in the consuming job even on a warm cache.
An older reader that ignores a sidecar can't enforce its restrictions.

Run these regression fixtures from a trusted Seikika checkout on Linux
with Python 3.11 or later, SQLite with JSON support and a matching build on your path.

```bash
python3 -B examples/portable-observations/smoke.py -v
python3 -B examples/portable-datasets/demo.py -v
```

Look for `OK` in both runs. The [dataset cases](https://github.com/seikika/seikika/blob/main/examples/portable-datasets/demo.py)
include original bytes, a Python SQL producer and required and optional
extensions. These tests use one CLI at a time.

To test two CLI builds, follow [the snapshot exercise](/data/snapshots/)
through export using the candidate build. Use only the disposable fixture.
Put the deployed dataset reader first on your path for replay. Keep the
same bytes and approved pin. Compare fields, relations, scores and the
wrong-state rejection. Repeat with the builds reversed in a fresh directory.
Never send grant-bound data to a reader that can't enforce the grants.

For observations, the [upgrade rehearsal](https://github.com/seikika/seikika/tree/main/experiments/evidence-contract#exercise-upgrades-and-rollback)
also pairs a frozen Go reader with a prospective Python reader.

## Rollback boundaries

Keep the last independently approved, still-fresh export and the matching
definitions. Roll back the producer first when an older reader needs an
older source shape. If no export meets current policy, stop and collect
again. Never strip a requirement, reset a clock or drop a grant to let an
older reader in. A signed tree may require the new reader until every
publisher can issue a separately authorized alternative.

For local reuse, restore the trusted live job and isolate the old cache.
For server reuse, [return to full calculation](/data/refresh/). Neither
step requires rewriting an exported dataset.
