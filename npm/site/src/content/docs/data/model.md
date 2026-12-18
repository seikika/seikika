---
title: From a measurement to a portal score
description: Follow coverage, SQL rows and native edits through collection, verification, federation and scoring. See what each form of reuse saves.
availability:
  requires: [distributed-inputs]
---

A coverage tool can run once while a report, a reviewer and a second job
all use its result. Each still needs to know **what ran, on which inputs,
when, and who was allowed to provide the result**. Those questions also
apply to database rows and to a service another team publishes.

## Follow one record

In the [SQLite lab](/data/learn/), a worker answers a query for two
projects. Trace just the API row. Each step adds information the next
step needs.

```text
SQLite at sql:inventory-17
  │  api, tier 1
  ▼
Worker result for this attempt
  │  inventory, project:api, observed time
  ▼
Controller checks task, time and both expected IDs
  │  accepted records
  ▼
Portal maps the project kind
  │  project:api { tier: 1 }
  ▼
quality checks entity.tier == 1
  └─► pass → gold
```

Change the tier to 2 in a new revision. The query succeeds, the row is
valid and the rule fails. Drop the web project from the reply instead.
The controller rejects the inventory **before** scoring either project.
A missing measurement must never look like a passing check.

## Choose the boundary to share

| Keep this work | Save this input | What the next reader still does |
| --- | --- | --- |
| A test or lint run | [Observation](/data/collect/) for named subjects | Validate the plan and map measured fields |
| A connector run | [Private cache entry](/data/plan/) for one task | Check the entry, fetch other inputs and score |
| Collection across a portal tree | [Private checkpoint or portable dataset](/data/snapshots/) | Verify the tree against matching definitions and evaluate it |
| Unchanged expressions on a server | [Previous generation in memory](/data/changes/) | Read all inputs and rebuild global results |

The original [Rust coverage pilot](https://github.com/seikika/seikika/pull/708)
separated running tests from evaluating their results. The
[delivery experiments](https://github.com/seikika/seikika/tree/main/experiments/evidence-contract)
also tried sharded CI, retries and independent readers. Their simulated
queues and protocols are research tools. For the CLI, start with the
[LCOV and Ruff files](/data/learn/). A missed line is a measured failure.
A missing packet under `require-existing` stops the report.

The same separation works for kinds other than files. A connector produces
records. The portal definition says how to map those records to entities
and resolve competing values. A query result alone can't reproduce a native
edit, an assessment or an external child report.

## Follow a tree across hosts

In the [two-workspace example](/data/snapshots/), the consuming job
can rebuild a relation and check an assessment queue with no source access.

| Producer input | Reader sees |
| --- | --- |
| Two service records | `service:api` and `service:db` |
| A relation declared by the portal | `service:api → uses → service:db` |
| A native value stored for the API | `tier = silver` with `native` provenance in the store example |
| Project revision and rubric | A missing review for `project:api` tied to the approved digest |
| Gateway publication | A public child view, without Gateway's private records |

A complete snapshot carries the inputs for the declared tree. The reader supplies
matching definitions, including the kinds, mappings and rules. Editing a
rule can invalidate that match. To run different definitions against one
database, share a source revision and produce inputs for each definition.
To combine public views only, [compose service reports](/concepts/federation/#share-a-standard-across-reports).

## Separate authority from delivery

```text
Trusted controller ─── state, age, grant, digest ──┐
                                                  ▼
Producer ───► cache or object storage ───► verify ───► score
                                             └──► stop
```

A digest from the same untrusted bucket as the bytes proves little.
An operator chooses the expected revision, allowed age and digest through
a separate channel. [Publisher grants](/data/trust/) can further limit
which component, reader, route and raw fields a signer can supply.
A valid signature still can't prove a query was honest or complete.

Treat a worker command as privileged and a cache read as a separate access
decision. A hit can skip the worker's authorization code. Isolate caches
by audience, restrict write access and protect raw inputs even when the
resulting report is public. [Check the reader capabilities](/data/compatibility/)
before moving any boundary between operators.
