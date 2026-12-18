---
title: Collect once and score five reports
description: Change a project tier in SQLite, follow the data across a simulated CI pipeline and count how many queries the reports run.
availability:
  requires: [distributed-inputs]
---

Your team wants five reports from one inventory. Should the database have to answer
the same question five times? You'll count the queries, change a project record
and see when Seikika refuses to reuse an answer.

## Set up a local lab

Start in an interactive Bash shell at the root of a trusted [Seikika checkout](https://github.com/seikika/seikika).
Use Linux, Python 3.11 or later with SQLite, and a CLI built from that checkout.
Check that your CLI supports the experimental worker interface.

```bash
seikika report --help | grep -- --input-workers
```

Look for `--input-workers <FILE>`. If it's missing, [build from source](/start/install/#build-from-source)
and put the resulting binary first on your path. The exercises use temporary
directories and local processes. You need no cloud account, server or database
credentials. Each command starts fresh and cleans up its own files.

## Score one file from two saved measurements

Imagine a continuous integration (CI) job has already checked `app.py`. Look at
the saved line coverage and run the [replay exercise](https://github.com/seikika/seikika/blob/main/examples/portable-observations/smoke.py).

```bash
cat examples/portable-observations/coverage.lcov.txt
python3 -B examples/portable-observations/smoke.py -v
```

In the LCOV file, `LF:3` means three executable lines and `LH:3` means all three
ran. The exercise pairs those counts with a saved Ruff lint report in SARIF
format. It gives Seikika an empty directory for connector programs. The only
way to score the file is to read the saved measurements.

Look for `test_reuse` and four more checks marked `ok`. Why does
`test_coverage_failure` print `ok`? It changes the measurements and checks that
the scorecard catches the missed line.

| Change to the input | Coverage rule | Lint rule |
| --- | --- | --- |
| Original files | Pass | Pass |
| Mark line 2 as missed | Fail | Pass |
| Add a Ruff finding | Pass | Fail |

The saved counts are [observations](/operators/observations/). To see the
two `reused` events, [run the report by hand](/data/collect/#score-saved-coverage-and-lint-files-in-ci).
Return to the checkout root before continuing. Next you'll start with a database
and decide when to collect its records.

## Watch the first query populate the cache

Run the [inventory lab](https://github.com/seikika/seikika/blob/main/examples/input-workers/lab.py)
with an empty local cache. A worker reads project tiers from SQLite for a
connector called `inventory`. The lab counts each `SELECT` on the inventory table.

```bash
python3 -B examples/input-workers/lab.py local
```

Read the three lines in order. The lab handles the refusals marked `(exit 2)`.

1. `require-existing` stops because the cache is empty.
2. `prefer-existing` allows collection on a miss. Look for `run then reuse`.
   The second report can now require the saved rows. Two reports cost one query.
3. The lab tightens the age limit to one second. The rows are older than that,
   so the next read stops even under `prefer-existing`. In your own job,
   [collect a fresh snapshot](/data/collect/) after checking which revision you need.

## Change a project tier

The [sample portal](https://github.com/seikika/seikika/blob/main/examples/input-workers/demo.py)
maps the `tier` column onto each project. Its `quality` scorecard awards gold
when `entity.tier == 1`. Predict the result for the API project when its tier
changes to 2. Run both versions.

```bash
python3 -B examples/input-workers/lab.py sql
python3 -B examples/input-workers/lab.py sql --tier 2
```

Compare your last line with the first.

```text
sql: project:api tier 1 pass, project:web tier 2 fail
sql: project:api tier 2 fail, project:web tier 2 fail
```

The API loses gold. The web project stays at tier 2. The second run creates
a new database and changes both the API row and the snapshot revision.

Now ask for a database revision the worker doesn't have. This time the lab
itself will exit with status 2.

```bash
python3 -B examples/input-workers/lab.py sql --wrong-state
```

Look for `wrong revision rejected before the inventory SELECT`. A rejected input
leaves you without a report. A tier of 2 still gives you a report with a failed
rule. To recover, use the matching revision and check that the API passes again.

```bash
python3 -B examples/input-workers/lab.py sql
```

## Pass the result to a second job

The next exercise simulates two CI jobs in different directories.

```bash
python3 -B examples/input-workers/lab.py ci
```

The first job exports a dataset, a collection of files with a manifest listing
their hashes. The lab removes the database. The second job fetches the dataset
from a local directory. Check that the score stays the same. A damaged cache
entry stops the read. The lab retries in a fresh cache using the original
approved digest. In real CI, [send the expected digest separately](/data/share/)
through a protected channel.

## Hand the query to a worker

What if the report runs on a machine that cannot reach the database? A worker
can run the query where the data lives. Here a local process plays the part of
the remote service.

```bash
python3 -B examples/input-workers/lab.py remote
```

The lab changes the attempt ID in a reply. Expect the report to reject the
answer, then accept a reply that matches the new request. Why two queries?
The worker already read the inventory before the lab changed the ID. Retrying
costs a second read. A matching ID links the reply to the attempt. You still
need to [authenticate the remote service](/data/workers/) when crossing a network.

## Add a second portal

A federation lets a parent portal evaluate a tree of components. Both the
parent and the billing team have a connector called `inventory`. How can the
parent tell which worker to call?

```bash
python3 -B examples/input-workers/lab.py federation
```

First the lab omits the child's worker. Check that no jobs start. Then it
binds the connector at `.` and `./billing` separately. Look for `project:api`
passing at the root and failing in billing. Each portal keeps its own result
when the lab replays the data after removing both databases.
The lab controls both components. For independent teams, [authorize each publisher](/data/trust/)
before you accept its records.

## Count the queries for five reports

```bash
python3 -B examples/input-workers/lab.py benchmark --consumers 5
```

```text
benchmark: 5 reports per policy, identical scores
inventory SELECTs: live=5, prefer-existing=1, saved=4
```

Five live reports run five inventory queries. Sharing the result takes one.
You saved four inventory reads while scoring the same records five times.
Try another consumer count from 2 to 25 and predict the number of reads before you run it.
This comparison counts inventory queries only. It tells you nothing about
network latency or the time to evaluate a large portal.

For your own application, [choose how to share the inputs](/data/snapshots/).
To see which scores a running server can reuse,
[change one service](/data/changes/).
