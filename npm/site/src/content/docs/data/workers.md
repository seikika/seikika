---
title: Run a query on a worker
description: Bind a report to a read-only SQLite query and adapt the same job to a private network or a remote scheduler.
availability:
  requires: [distributed-inputs]
---

Use a worker when the report should request a fresh measurement from a
particular source. The CLI starts a local command. That command can query
a database directly or hand one job to your scheduler. If the two sides
can't communicate during the report, [send a dataset](/data/share/) instead.

## Bind a read-only query

Start in Bash at the root of a trusted
[Seikika checkout](https://github.com/seikika/seikika) on Linux. Use Python 3.11
or later with SQLite and a [source build](/start/install/#build-from-source)
whose `seikika report --help` lists `--input-workers`. Keep its absolute
directory on `PATH`. Stop on any error. Keep this shell for the optional
[export to a second job](/data/share/#adapt-the-jobs-to-a-private-sqlite-query).

Create a private working directory. Copy the example worker and use the
[example portal](https://github.com/seikika/seikika/blob/main/examples/input-workers/demo.py)
that declares `inventory` as a remote connector.

```bash
repo=$PWD
cd examples/input-workers &&
work=$(mktemp -d) &&
cp worker.py "$work/" &&
python3 -B -c 'import demo; print(demo.PORTAL)' >"$work/seikika.yaml" &&
cd "$work" &&
pwd
```

In `plan.json`, list the two project IDs and set the maximum age to one
hour. Start with `live` to check that the worker can read the database.

```bash
cat >plan.json <<'JSON'
{
  "format": "seikika.inputs/1",
  "policy": "live",
  "sources": [{
    "component": ".",
    "connector": "inventory",
    "procedure": "project-tiers-v1",
    "expected": {"project": ["project:api", "project:web"]},
    "maxAgeSeconds": 3600
  }]
}
JSON
```

Save `workers.json` beside the plan. This file chooses the executable and
the database. Only a trusted operator should control it. Here the command
uses your current directory and `PATH`. In production use absolute paths
and restrict write access to the command and its configuration.

```bash
cat >workers.json <<'JSON'
{
  "format": "seikika.workers/1",
  "bindings": [{
    "component": ".",
    "connector": "inventory",
    "issuer": "warehouse",
    "command": ["python3", "-I", "worker.py", "inventory.sqlite"],
    "timeoutSeconds": 10
  }]
}
JSON
```

Preview the selection before creating the database.

```bash
args=(--input-plan plan.json --input-workers workers.json --input-state sql:inventory-17)
args+=(--skip seikika,seikika-assessments)
seikika report . "${args[@]}" --plan-inputs
```

Expect `"action":"run"` and `"worker":true`. A preview can check a binding
without testing database access. The two skips isolate the example query.
Review the impact on other rules before using skips in your portal.

## Check the snapshot and the scores

After [binding the worker](#bind-a-read-only-query), stay in `$work` and create two rows. Keep the original time of each measurement separate from
the time of the snapshot. Only this example assigns synthetic times.

```bash
(
set -e
python3 - <<'PY'
import sqlite3, time

captured = int(time.time())
measured = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(captured - 20))
with sqlite3.connect("inventory.sqlite") as db:
    db.execute("CREATE TABLE snapshot(state TEXT, captured INTEGER)")
    db.execute("INSERT INTO snapshot VALUES (?, ?)", ("sql:inventory-17", captured))
    db.execute("CREATE TABLE inventory(name TEXT PRIMARY KEY, tier INTEGER, measured TEXT)")
    db.executemany("INSERT INTO inventory VALUES (?, ?, ?)",
                   [("api", 1, measured), ("web", 2, measured)])
print("Expected oldest", captured - 20)
PY
seikika report . "${args[@]}" -o json >scores.json
python3 -c 'import json; print(json.load(open("scores.json"))["scores"]["quality"])'
)
```

The [worker](https://github.com/seikika/seikika/blob/main/examples/input-workers/worker.py)
checks the procedure and reads both tables in one read-only transaction.
Look for an `input-worker` event on standard error with `records` equal
to 2 and `oldest` equal to the printed Unix time. The `critical` rule
tests `entity.tier == 1`.

| SQLite row | Mapped project and result |
| --- | --- |
| `api, 1` | `project:api` passes and earns `gold`. |
| `web, 2` | `project:web` fails and has level `none`. |

If you see `input worker failed`, check the database path, snapshot state
and [row times](/data/protocol/#records-and-clocks). The CLI passes only
`PATH` from its environment and discards the command's standard error.
For your own worker, inspect its protected log.

To reuse the query, change `policy` in `plan.json` from `live` to
`prefer-existing`. Run this block before the oldest row reaches one hour.
If it expires, [start again](#bind-a-read-only-query) in a new temporary directory.

```bash
args+=(--input-cache cache)
(
set -e
mkdir cache
seikika report . "${args[@]}" -o json >first.json
seikika report . "${args[@]}" --plan-inputs
seikika report . "${args[@]}" -o json >second.json
python3 -c 'import json; print(json.load(open("second.json"))["scores"]["quality"])'
cmp first.json second.json
)
```

The first report queries SQLite again because `live` left the cache empty.
Check for `input-stored`. Its digest covers the cache entry.
The digest in `input-worker` covers the worker reply.
Expect `reuse` in the preview and no `input-worker` event on the second report.
Check both scores again. `cmp` should print nothing. To [send the result to another job](/data/share/#adapt-the-jobs-to-a-private-sqlite-query),
stay in this shell and keep the directory until export. Remove the private
directory after returning with `cd "$repo"` when finished.

## Run inside a private network

1. Place the worker where it can reach the database. If the CLI can run
   there too, keep the same local binding. Export a [dataset](/data/share/)
   for readers outside the network.
2. Give the worker read-only access to a fixed query. Load credentials from
   a protected local source. Keep secrets out of arguments, plans and jobs.
3. Check the requested state against the real snapshot inside the transaction.
   Verify every expected ID before returning any rows. For a paged service,
   check the account, time window and final page against the same revision.
4. Change the state when the data changes and the procedure when the query
   changes. Check a wrong state with `live` in staging. Expect exit 2.
   A warm cache can hide a broken connection.
5. Authorize every reader before running the report. A cache hit bypasses
   both the worker and the database access check. Isolate each cache by
   audience. If the database must authorize each read, keep `live`.

## Dispatch through a scheduler

If the CLI must run elsewhere, bind a local adapter to the same source.
Keep the query on the private worker. Seikika supplies the
[job and result messages](/data/protocol/). You supply the transport.

The request and reply cross the network in two steps.

1. The report host sends a job through its local adapter to your scheduler.
   The scheduler dispatches it to the SQL worker in the private network.
2. The worker returns checked rows through the scheduler and adapter
   to the CLI.

### Connect your scheduler

1. Configure the adapter with one approved endpoint and an authenticated
   channel. Allow the caller to request only the agreed portal, source,
   procedure and access scope. Reject command text and SQL from callers.
2. Forward the whole job. Track each dispatch by `attempt`. Set a remote
   lease and leave time for cancellation before `timeoutSeconds` expires.
   Killing the local adapter alone can leave a remote job running.
3. Wait for the complete reply. Check its origin and echoed job. Return one
   result on standard output and exit zero. On timeout or a partial result,
   cancel the job and exit with an error. Never forward a late reply to a
   later attempt.
4. In staging, force a timeout. Check that the scheduler cancels the job
   and that the adapter rejects a late reply on the next attempt.

### Rehearse a retry locally

Return to the checkout root with the same CLI on `PATH`.

```bash
python3 -B examples/input-workers/lab.py remote
```

Two local processes simulate the scheduler. The rehearsal checks the
reply without testing your network or authentication.

| Dispatch | Cumulative inventory queries |
| --- | --- |
| The relay changes the attempt. The CLI exits 2. | 1 |
| The worker echoes the new attempt. The CLI accepts the reply. | 2 |

A retry can cost another query. Use read-only jobs and check the
[task and attempt fields](/data/protocol/) before adding retries.
