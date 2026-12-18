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
whose `seikika report --help` lists `--input-workers`.

Create a private working directory. Copy the example worker and use the
[example portal](https://github.com/seikika/seikika/blob/main/examples/input-workers/demo.py)
that declares `inventory` as a remote connector.

```bash
cd examples/input-workers
work=$(mktemp -d)
cp worker.py "$work/"
python3 -B -c 'import demo; print(demo.PORTAL)' >"$work/seikika.yaml"
cd "$work"
pwd
```

In this directory, save `plan.json`. Ask for an exact list of projects
and observations at most one hour old. Use `live` to check the worker
before enabling reuse.

```json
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
```

Save `workers.json` beside the plan. This file chooses the executable and
the database. Only a trusted operator should control it. Here the command
uses your current directory and `PATH`. In production use absolute paths
and restrict write access to the command and its configuration.

```json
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

Create two rows. Keep the original time of each measurement separate from
the time of the snapshot. Only this example assigns synthetic times.

```bash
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
PY
seikika report . "${args[@]}" -o json >scores.json
python3 -c 'import json; print(json.load(open("scores.json"))["scores"]["quality"])'
```

The [worker](https://github.com/seikika/seikika/blob/main/examples/input-workers/worker.py)
checks the procedure and reads both tables in one read-only transaction.
Find `input-worker` on standard error. Expect two records and an `oldest`
time 20 seconds before capture.

| SQLite row | Worker record | Portal field | Rule `entity.tier == 1` |
| --- | --- | --- | --- |
| `api, 1` | `project:api` | `tier = 1` | Pass, gold |
| `web, 2` | `project:web` | `tier = 2` | Fail, below gold |

To reuse that query, change `policy` to `prefer-existing` and run the
following commands within the hour.

```bash
mkdir cache
args+=(--input-cache cache)
seikika report . "${args[@]}" -o json >first.json
seikika report . "${args[@]}" --plan-inputs
seikika report . "${args[@]}" -o json >second.json
cmp first.json second.json
```

The first command after setup queries again because `live` wrote no slot.
Expect `reuse` in the preview and no `input-worker` event on the second report.
`cmp` should print nothing. To [send the result to another job](/data/share/#adapt-the-jobs-to-a-private-sqlite-query),
stay in this shell and keep the directory until export. Remove the private
directory when finished.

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

```text
Report host                      Private network
CLI ── job ──► local adapter ───► scheduler ──► SQL worker
CLI ◄─ reply ─ local adapter ◄─── scheduler ◄── checked rows
```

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
4. Test the retry path from the checkout root in a fresh shell.

```bash
python3 -B examples/input-workers/lab.py remote
```

This uses two local processes to simulate a scheduler. It exercises the
reply check without testing your network or authentication.

| Dispatch | Reply | Outcome |
| --- | --- | --- |
| First | Relay changes the attempt | CLI exits 2 after one query |
| Retry | Worker echoes the new attempt | CLI accepts the second query |

A retry can cost another query. Use read-only jobs and check the
[task and attempt fields](/data/protocol/) before adding retries.
