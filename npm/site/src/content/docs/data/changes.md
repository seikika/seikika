---
title: Change one service and follow its dependencies
description: Make one native edit on two disposable servers. Predict which fields change and count the evaluations the server can reuse.
availability:
  requires: [distributed-inputs]
---

A service stops running. Does its database still have a live consumer?
You'll change one field and see why the answer can change for a second
service whose own record stayed the same.

## Predict what will change

In the [three-service example](https://github.com/seikika/seikika/blob/main/examples/input-workers/refresh.py),
the API depends on DB. Docs has no connection to either service.
All three start with `active = true`.

The `health` scorecard checks each service's `active` field.
The server also computes `needed` for each service. A service has
`needed = true` if an active service depends on it.

```text
inbound.dependsOn.exists(s, s.active)
```

Only DB starts with `needed = true`. Imagine setting the API's `active`
field to `false` while keeping its dependency on DB. Which services will
need a new calculation? Which `needed` values will actually change?

## Run the edit

Start at the root of a trusted Seikika checkout on Linux. Use Python 3.11
or later, a [matching source build](/start/install/#build-from-source)
on your path and a host that allows you to bind loopback ports.

The script starts two disposable in-memory servers in turn. On each server
it writes `false` directly to the API's `active` field. This direct edit is
a **native value** in the portal. The script waits for a snapshot that
includes the edit before comparing the results.

- In `full` mode the server recalculates everything.
- In `verify` mode the server also tries an incremental calculation that
  reuses earlier work. It compares the two results and serves the full one.

```bash
python3 -B examples/input-workers/refresh.py
```

The script closes each server on exit. If binding fails, use a host that
allows local connections. Keep development authentication on loopback.

```text
api.active true -> false, health.live pass -> fail
db.needed true -> false
docs unchanged
verify cold reused mappings=0/3 computed=0/3 walks=0/0 outputs=0/3
verify edit reused mappings=3/3 computed=1/3 walks=0/0 outputs=1/3
full and verify agree on all fields and scorecards
```

## Read the second refresh

Compare your predictions with the first three lines.

- The API becomes inactive and fails the `live` rule. Its own `needed`
  value stays false because nothing depends on the API.
- DB loses its only active consumer, so `needed` changes from true to false.
- Docs stays active with `needed = false`.

The example reads direct dependencies. It declares no relation paths,
so both runs report `walks=0/0`.

The `verify` lines give totals for the incremental calculation. On the
first load the server has no earlier work to reuse. After the edit,
`computed=1/3` means it reused one service's computed fields.
The [reuse conditions](/data/derivation/#reuse-keys) explain which service
that was. Follow each service down its column from mapping to
computed fields and then to local outputs.

| Step | API | DB | Docs |
| --- | --- | --- | --- |
| Map | Reuse | Reuse | Reuse |
| Fields | Run | Run | Reuse |
| Output | Run | Run | Reuse |

The server applies native edits after mapping, so all three source records
still match. The API has a new field value and DB has a consumer with
changed inputs. The server recomputes fields for both services, even
though the API's `needed` value stays the same. Both services now have
different final fields, so the server evaluates their local outputs again.
Only Docs reuses all three steps.

Both servers read the complete snapshot. The counters measure neither
elapsed time nor SQL queries. To measure the cost on your own workload,
[test incremental refreshes](/data/refresh/). To count inventory queries
across separate CLI reports, [run the SQLite lab](/data/learn/).
