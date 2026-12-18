---
title: Change one service and follow its dependencies
description: Make one native edit on two disposable servers. Predict which fields change and count the evaluations the server can reuse.
availability:
  requires: [distributed-inputs]
---

A service stops running. Does its database still have a live consumer?
You'll change a single field and see why the answer can change on a
second entity whose own record stayed the same.

## Predict what will change

The [three-service example](https://github.com/seikika/seikika/blob/main/examples/input-workers/refresh.py)
starts with these values. The arrow runs from the consumer to its database.

```text
API  ──── dependsOn ────► DB             Docs
active = true             needed = true  no consumers
```

The `health` scorecard tests the API's `active` field. The computed field
`needed` on each service looks back along incoming edges.

```text
inbound.dependsOn.exists(s, s.active)
```

Before running the example, pick the services that need a new `needed`
calculation if the API becomes inactive. Keep Docs in your prediction.

## Run the edit

From a trusted Seikika checkout on Linux, use Python 3.11 or later, a
[matching source build](/start/install/#build-from-source) on your path
and permission to bind loopback ports.

```bash
python3 -B examples/input-workers/refresh.py
```

The script starts disposable in-memory servers with development authentication.
It writes `false` to the API's native `active` field and waits for a snapshot
that includes the write. It closes both servers on exit.
If binding fails, use a host that allows local connections. Keep development
authentication on loopback.

```text
api.active true -> false, health.live pass -> fail
db.needed true -> false
docs unchanged
verify cold reused mappings=0/3 computed=0/3 outputs=0/3
verify edit reused mappings=3/3 computed=1/3 outputs=1/3
full and verify agree on all fields and scorecards
```

## Read the second refresh

Each column represents one service. Follow the change from top to bottom.

| Candidate work | API | DB | Docs |
| --- | --- | --- | --- |
| Map source record | Reuse | Reuse | Reuse |
| Compute fields | Run | Run | Reuse |
| Evaluate local outputs | Run | Run | Reuse |

The native edit happens after mapping. The API has a new field value and
DB has a consumer with new inputs. Both need computation. The changed
`needed` value also makes DB's old local outputs unsafe to reuse.
Only Docs can reuse all three groups.

Both servers read a complete snapshot. The server in `verify` mode also
runs a full calculation for comparison and serves that result. The counts
describe its candidate. They tell you nothing about elapsed time or SQL
queries saved. To measure the latter, [run five reports](/data/learn/).

[Try verification on your server](/data/refresh/) or check the
[exact reuse conditions](/data/derivation/).
