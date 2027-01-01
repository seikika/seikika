---
title: From a measurement to a portal score
description: Follow coverage, SQL rows and native edits through collection, verification, federation and scoring. See what each form of reuse saves.
availability:
  requires: [distributed-inputs]
---

A SQLite query returns a project with the wrong tier. Did the query fail? Did the reader reject the record? Or did the project fail a rule?

The [SQLite lab](/data/learn/) separates those decisions. Five reports can use the same row and still reach different conclusions about it.

## Follow one record

In the lab, a worker runs a fixed query for the `inventory` connector.
The worker returns one **record** per project, with an ID, measured values
and the time of measurement. The **portal definition** specifies how to
turn those records into entities, resolve competing values and score
the results.

1. SQLite supplies the API row with `name = api` and `tier = 1` at revision
   `sql:inventory-17`.
2. The worker returns the project records with the original job so the
   controller running the report can match the reply to this attempt.
3. The controller checks the job, the measurement times and the complete
   inventory. It expects both `project:api` and `project:web`.
4. The portal maps the API record to a project with `tier = 1`.
   The `critical` rule on the `quality` scorecard checks `entity.tier == 1`.
   The API passes and earns gold.

Three changes illustrate where a report can stop.

| Change | Outcome |
| --- | --- |
| The API moves to tier 2 in the next revision. | The report runs. The API fails `critical`. |
| The reply omits the web project. | The controller rejects the incomplete inventory before scoring either project. |
| The requested revision differs from the database revision. | The worker stops before it queries the inventory table. |

The [tier and revision exercises](/data/learn/#change-a-project-tier)
let you compare the first and last cases.

## Choose the boundary to share

Every CLI report applies the portal's rules again because the saved
measurement supplies only the inputs to those rules. What else a reader
needs depends on which work you want to reuse.

| Work to reuse | What the next reader does |
| --- | --- |
| A test or lint run | Check the plan and map the measurements in [observation packets](/data/collect/). |
| A connector run | Check the [private cache entry](/data/plan/) for that task and collect other inputs. |
| Collection across a portal tree | Verify a [complete dataset or private checkpoint](/data/snapshots/) against matching definitions. |
| Calculations on a running server | Compare inputs with [previous results in memory](/data/changes/) and rebuild global results. |

For example, a coverage packet can tell the reader that a test missed a line.
The coverage rule fails. If the packet itself is missing, `require-existing`
stops the report. The [coverage and lint exercise](/data/learn/#score-one-file-from-two-saved-measurements)
shows how the reader uses results from two tools.

## Follow a tree across hosts

A query alone can't reproduce a value written directly to a portal, a
review or an external child report. In the [two-workspace example](/data/snapshots/),
a complete snapshot lets the second job rebuild a service relationship and
check the assessment queue without contacting the original sources.

| Producer input | What the reader sees |
| --- | --- |
| Two service records | `service:api` and `service:db` |
| A declared relation | The API uses DB. |
| A native value for the API | The tier is `gold` in the fixture. In the separate store example it's `silver` with `native` provenance. |
| Project revision and rubric | A missing review for `project:api` tied to the approved digest |
| Gateway publication | A public child view without Gateway's private records |

The reader supplies matching definitions, including the kinds, mappings
and rules. Editing a rule can invalidate that match. To run different
definitions against one database, share a source revision and produce
inputs for each definition. To combine public views only,
[compose service reports](/concepts/federation/#share-a-standard-across-reports).

## Separate authority from delivery

Someone who can write to a storage bucket can replace a file and its
checksum together. In the [two-job workflow](/data/share/#pass-an-artifact-between-github-actions-jobs),
the reader gets its expectations separately from the files.

1. The trusted producer sends the approved digest of `dataset.json`
   through a protected job output.
2. The reader checks the downloaded manifest against that digest and
   verifies the parts listed in the manifest. The operator also sets
   the expected revision and maximum age.
3. If a digest differs, the reader stops before scoring. The job output
   still identifies the original manifest.

For independent publishers, the reader checks [local grants and publisher
signatures](/data/trust/) for each component. These checks limit who can
supply which fields, for which reader and by which route. A valid signature
still can't prove a query was honest or complete.

A cache hit can skip the worker's authorization code. Restrict who can run
worker commands, isolate caches by audience and limit write access. Protect
raw inputs even when the resulting report is public.
[Check reader compatibility](/data/compatibility/) before another team
starts reading your exports.

## Further reading

The [Rust coverage pilot](https://github.com/seikika/seikika/pull/708)
separated running tests from evaluating their results. The
[delivery experiments](https://github.com/seikika/seikika/tree/main/experiments/evidence-contract)
also explored splitting work across jobs, retries and independent readers.
Their simulated queues and protocols are research tools.
