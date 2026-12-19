---
title: Producer and reader compatibility
description: Check what each CLI can read, test an upgrade with two builds and find a safe rollback path.
availability:
  requires: [distributed-inputs]
---

Two builds can print the same version and support different options.
Check the installed command-line interface (CLI) on **both** the producer
and the reader. In Bash, run the following commands on each host.

```bash
seikika --version
seikika report --help | grep -E -- 'observations|collection|dataset|input'
seikika assess check --help | grep -E -- 'observations|dataset|input'
```

Look for the exact flags your job uses. If a flag is missing, check the
[CLI reference](/start/cli/) for your edition and [install a compatible build](/start/install/).

## Capability matrix

| Handoff | What the two ends need |
| --- | --- |
| [Observation v1](/data/formats/) | An external producer or `--capture-observations`. The reader uses `--observations` with an approved observation plan. |
| Private checkpoint | The same build for `--capture-inputs` and `--replay-inputs`. |
| [Dataset v1](/data/snapshots/) | An independent producer or `--export-dataset`. The `--dataset` reader must support the profile and source types. |
| [Local plan](/data/plan/) | `--input-plan` and optionally `--input-workers` on the producer. Share a dataset between installations. Keep caches private. |
| [Remote storage](/data/origins/) | A reader with `--dataset-origin`, or a trusted job that stages the exact files in a private directory first. |
| [Independent publishers](/data/grants/) | Each publisher signs an attestation. The reader must enforce `--dataset-grants` on every read. |
| [Server refresh](/data/derivation/) | One server process. [Verify the log entry](/data/refresh/) for an edited snapshot. Older builds may ignore the setting. |

The [0.13 observation profile](https://github.com/seikika/seikika/tree/8c9d261e0b58db59968e1fda7b22cc664f551bef/examples/portable-observations)
predates complete datasets. The [0.14 source](https://github.com/seikika/seikika/tree/c9e0bbbba1158234f6f609bb62361c148dc63b63/examples/portable-datasets)
includes checkpoints and datasets. Planning, remote storage, grants,
incremental refresh and worker dispatch came later.

The public v1 formats cover observations and datasets. Treat input plans,
adapter configuration, grants, worker messages and private caches as
specific to the builds that use them.

## What happens with different generations?

| Input | Expected result |
| --- | --- |
| Historical v1 bytes | A newer reader accepts supported sources if the inputs are still fresh, pinned and authorized. |
| Optional extension with no new semantics | An older v1 reader can ignore it and forward the original bytes. |
| Unknown required feature or part type | The reader stops before scoring. |
| Worker collects for an in-image connector | A compatible reader can replay the complete dataset without the worker. |
| Worker supplies a remote push source without a store snapshot | Readers expecting a store for that source reject it. |

## Test one build

Start in a trusted Seikika checkout on Linux with Python 3.11 or later,
SQLite with JSON support and a matching source build on your path.

```bash
python3 -B examples/portable-observations/smoke.py -v
python3 -B examples/portable-datasets/demo.py -v
```

Look for `OK` in both runs. The [dataset cases](https://github.com/seikika/seikika/blob/main/examples/portable-datasets/demo.py)
include original bytes, a Python SQL producer and required and optional
extensions. Each command uses one CLI. The [observation upgrade rehearsal](https://github.com/seikika/seikika/tree/main/experiments/evidence-contract#exercise-upgrades-and-rollback)
pairs a frozen Go reader with a prospective Python reader.

## Rehearse an upgrade with two builds

**Upgrade readers first.** Keep the old producer until the new reader
can process the current export and enforce your access policy.

1. Use a disposable shell. Put the absolute directory of the deployed
   CLI first on `PATH`. Follow the [two-workspace exercise](/data/snapshots/)
   through **Export the tree**.
2. Put the new CLI first on `PATH`. Keep the same directory, files and pin.
   Follow **Rebuild and compare**. Expect `gold service:db` and exit 2 for
   the wrong revision. If the reader supports assessment replay, check
   for the missing review of `project:api` with the same digest.
3. Clean up the fixture. Repeat in a fresh shell with the two builds
   reversed. Use only the disposable fixture for this test.
4. Before switching producers, test every new source type. For independent
   publishers, [test a revoked key on a warm cache](/data/trust/).
   Require a refusal. Never send restricted data to a reader that
   can't enforce the grants.

Close the test shell to restore your original path. A failed reverse
test can rule out a reader rollback while the new producer is active.

## Rollback boundaries

Keep the last approved, still-fresh export and matching definitions.
Roll back the producer first if an older reader needs an older source
shape. If no export meets current policy, stop and collect again.
Never strip a requirement, reset a clock or drop a grant to make a file
load. You may need the new reader until every publisher can issue a
separately authorized alternative.

For local reuse, restore the trusted live job and isolate the old cache.
For server reuse, [return to full calculation](/data/refresh/). Neither
step requires rewriting an exported dataset.
