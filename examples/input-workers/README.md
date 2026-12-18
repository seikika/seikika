# Run a SQL query near the data

A report can ask a worker for the project inventory and use its answer for
both scoring and a portable export. The [Python worker](worker.py) reads a
single SQLite snapshot. The [demo](demo.py) checks the same scores again
after deleting the database and worker configuration.

## Run the checks

From the checkout root, use Python 3.11 or later with SQLite to exercise
the worker on its own.

```sh
python3 -B examples/input-workers/demo.py Inventory.test_worker
```

Expect one passing test. It checks that the worker preserves the original
measurement times and refuses a different database revision, an unauthorized
component, an extra command or a partial inventory.

Put a trusted source build of Seikika on your PATH. Check that
`seikika report --help` lists `--input-workers`, then run both tests.

```sh
python3 -B examples/input-workers/demo.py
```

Expect two passing tests. The second test previews the plan while the
database is unavailable, then restores the database for the report.
The API earns gold at tier 1 and the web project misses gold at tier 2.
Offline replay gives the same scores. Both tests use temporary directories
and local processes. They need no network or server.

## Count the database reads

With the same tools on Linux, run the [lab](lab.py) at the checkout root.
It creates temporary databases and worker bindings. No server is required.

```bash
python3 -B examples/input-workers/lab.py all
python3 -B examples/input-workers/lab.py benchmark --consumers 5
```

| Scenario | What to look for |
| --- | --- |
| `local` | Empty and expired slots stop required reads. Two successful reports need one query. |
| `sql` | The API passes at tier 1. Add `--tier 2` to make it fail. |
| `ci` | An unavailable worker stops publication. After a retry, a second directory replays the export without the database and rejects a corrupt cache. |
| `remote` | The simulated relay returns the wrong attempt. A retry costs a second query. |
| `federation` | Billing and the root disagree about the same ID. Both results survive replay. |

Replace `all` with one scenario to isolate it. The final command counts
SQLite statements against the inventory table. All five scores agree across
policies. Use this comparison for work counts only.

```text
benchmark: 5 reports per policy, identical scores
inventory SELECTs: live=5, prefer-existing=1, saved=4
```

## Check the next boundary

Try each exercise separately. Both use temporary data and require the
matching checkout and binary.

```bash
python3 -B examples/input-workers/sign.py
python3 -B examples/input-workers/refresh.py
```

- [Authorize two publishers](sign.py) needs OpenSSL 3 with Ed25519.
  Expect a successful read, four refusals on a warm cache and a successful
  key rotation while the origin is empty.
- [Verify a native edit](refresh.py) needs loopback sockets. Two disposable
  servers compare fields and scorecards. Look for three reused mappings
  and one reused computed group after the edit. This example checks
  the current diagnostic text. It can change between builds.

[Follow the complete data tutorial](../../npm/site/src/content/docs/data/learn.md)
from saved coverage and lint reports to federated SQL inventory.

## Rehearse storage revocation

On a disposable Linux host, put Garage 2.1.0, AWS CLI 1.46.3, OpenSSL 3
and a trusted Seikika build with `--dataset-origin` and `--dataset-grants`
on your PATH. Run this optional [S3 test](s3.py) from the checkout root
with Python 3.11 or later. It needs local sockets and creates a temporary
bucket, credentials and certificates. Leave cloud credentials unset.

```sh
python3 -B examples/input-workers/s3.py -v
```

Expect one passing test. A missing manifest or interrupted download stops
the report. Revoking bucket access leaves cached data readable. Revoking
the publisher key blocks that same read. After key rotation and cache
removal, the reader needs storage access again.

If those checks fail, keep the dataset private. Check the tool versions
and repeat in a clean environment. See the [local results and limits](../../docs/research-log/2026-12-18-data-recovery.md)
before using an [S3 origin](../../docs/design/dataset-transport.md).

## Route a source

The demo generates two files. Keep them under operator control. The
[input plan](../../docs/design/input-planner.md) declares the approved
inventory, procedure revision and age limit even for a live worker.

```json
{
  "format": "seikika.inputs/1",
  "policy": "live",
  "sources": [{
    "component": ".",
    "connector": "inventory",
    "procedure": "project-tiers-v1",
    "maxAgeSeconds": 3600,
    "expected": {"project": ["project:api", "project:web"]}
  }]
}
```

The worker map selects the program. The demo substitutes absolute paths for
the Python interpreter, script and database. For a child portal, match the
same component path in both files and authorize it in the worker.

```json
{
  "format": "seikika.workers/1",
  "bindings": [{
    "component": ".",
    "connector": "inventory",
    "issuer": "warehouse",
    "command": ["/usr/bin/python3", "-I", "/opt/inventory/worker.py", "/data/inventory.sqlite"],
    "timeoutSeconds": 10
  }]
}
```

The demo passes `--input-plan plan.json --input-workers workers.json` and
`--input-state sql:inventory-17` to `seikika report`. The preview uses
`--plan-inputs`. Inspect the task digest and worker selection before running
a new route. A failure stops collection. Check the database revision,
authorized subjects and measurement clocks before retrying.

## Use a scheduler

A trusted adapter can forward the same job to a private network or a CI
runner. Keep the database path and SQL at the worker. Send one JSON job
on standard input, then close the stream. Return one complete JSON result
on standard output and exit successfully. Keep both ends of this
experimental protocol on matching versions. Use
[portable datasets](../../docs/design/portable-datasets.md) for interchange.

The [worker](worker.py) accepts a `seikika.input-job/1` request. It returns
`seikika.input-result/1` with the exact request in `job`, a `status` of
`complete`, the snapshot time in `observed` as whole Unix seconds, and a
`records` array. Every record needs its original `observed_at` time as
`YYYY-MM-DDTHH:MM:SSZ`. The CLI checks that every expected ID occurs
once for its kind. An empty inventory still needs a fresh snapshot time.

- Authenticate the service and authorize the issuer, portal, component and
  procedure before reading. Verify the requested state against the data.
  The task digest and fresh attempt ID correlate a reply. They provide
  no proof of who sent it.
- Treat the worker map as executable code. Pin absolute paths. The adapter
  inherits the working directory, PATH and the caller's file and network
  access. The CLI clears other environment variables and discards worker
  diagnostics. Keep secrets out of arguments, plan fields and logs.
- Change the procedure revision when the code, query, credential scope or
  tool versions change. The task includes the command arguments and portal
  definition by digest. It cannot detect a new binary at the same path.
- Set a remote lease and cancel abandoned jobs. The CLI limits local I/O
  and exit time and caps each reply at 16 MiB. It attempts to stop the
  local process group on Unix. Detached jobs, remote jobs and descendants
  on other platforms can outlive the CLI.

The demonstration controls the whole temporary directory. In production,
get the expected dataset digest and state from a protected channel before
[replaying an export](../portable-datasets/README.md).

## Roll out to mixed versions

Upgrade readers before delegating a remote push connector. An older reader
can replay a complete dataset from a delegated in-image connector. It rejects
a remote push connector without a store snapshot. The new reader checks
the same pinned dataset without needing access to the worker. A consumer
that needs independent publisher authorization must also support
[signed grants](../../docs/design/dataset-trust.md). Keep those options in
the trusted consuming job.

To disable dispatch, remove the worker binding for an in-image connector.
A remote push connector needs a store snapshot, a pinned replay or an explicit
skip once its worker is removed.
