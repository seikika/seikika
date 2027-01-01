---
title: Collect once and score five reports
description: Count SQLite queries across five reports, change a project tier and see when Seikika refuses to reuse a result.
availability:
  requires: [distributed-inputs]
---

Make a prediction before you run the example. How many reads will five reports make against one SQLite inventory?

You'll count the queries, change a project and compare two outcomes. In one, the project fails a rule. In the other, the reader refuses to use the input at all.

## Set up a local lab

Start in interactive Bash at the root of a trusted [Seikika checkout](https://github.com/seikika/seikika)
on Linux. Use Python 3.11 or later with SQLite and a [CLI built from that checkout](/start/install/#build-from-source).
Put the absolute path to the build directory first on `PATH`.
Check that your CLI supports the experimental worker interface.

```bash
seikika report --help | grep -- --input-workers
```

Look for `--input-workers <FILE>`. If it's missing, check which build your
shell uses. Each exercise starts fresh in a temporary directory and cleans
up its files. You need no cloud account, server or database credentials.

## Count the queries for five reports

From the [lab checkout](#set-up-a-local-lab), run five reports in sequence
under each of two policies. A **worker** is a program that runs the query
for Seikika. The [inventory lab](https://github.com/seikika/seikika/blob/main/examples/input-workers/lab.py)
counts each `SELECT` the worker runs on the inventory table.

- `live` queries SQLite for every report.
- `prefer-existing` first looks in a **cache**, a private directory of saved
  results. Here the cache starts empty. The first report can collect the
  rows and save them for the next report.

All five reports request the same database revision. Predict how many
queries each policy will run, then compare your counts with the output.

```bash
python3 -B examples/input-workers/lab.py benchmark --consumers 5
```

```text
benchmark: 5 reports per policy, identical scores
inventory SELECTs: live=5, prefer-existing=1, saved=4
```

| Policy | Queries | Reports scored |
| --- | --- | --- |
| `live` | 5 | 5 |
| `prefer-existing` | 1 | 5 |

The scores match. `saved=4` counts the four queries the cache avoided.
Each report still evaluates its rules. This comparison measures inventory
reads only. It tells you nothing about network latency or scoring time.

Try the [simulator's three reports](/data/#how-often-does-the-query-run)
with an empty cache. How many queries will you save now?

```bash
python3 -B examples/input-workers/lab.py benchmark --consumers 3
```

Look for `live=3, prefer-existing=1, saved=2`. You can try any count
from 2 to 25 in the lab.

## Watch the first query populate the cache

This time, start with an empty cache and forbid collection. Then let
one report populate the cache and see what happens when the rows expire.
Run this exercise from the [checkout root](#set-up-a-local-lab).

```bash
python3 -B examples/input-workers/lab.py local
```

Read the three lines in order. The lab checks both expected CLI failures
marked `(exit 2)` and continues.

1. `require-existing` stops because the cache is empty.
2. `prefer-existing` allows collection. Look for `run then reuse`.
   The second report can now require the saved rows. Two reports cost one query.
3. The lab tightens the age limit to one second. The rows are older than that.
   Even `prefer-existing` stops without running the worker again.

An expired result needs your attention. Check the revision you need before
[authorizing a refresh](/data/plan/#policies).

## Change a project tier

The [sample portal](https://github.com/seikika/seikika/blob/main/examples/input-workers/demo.py)
maps the `tier` column onto each project. Its `quality` scorecard awards gold
when `entity.tier == 1`. Predict the result for the API project when its tier
changes to 2. Run both versions from the [checkout root](#set-up-a-local-lab).

```bash
python3 -B examples/input-workers/lab.py sql
python3 -B examples/input-workers/lab.py sql --tier 2
```

```text
sql: project:api tier 1 pass, project:web tier 2 fail
sql: project:api tier 2 fail, project:web tier 2 fail
```

The API loses gold. The web project stays at tier 2. The second run creates
a new database and changes both the API row and the snapshot revision.

The **input state** identifies the revision the operator expects.
Now request a revision the worker doesn't have. This time the lab itself
exits with status 2.

```bash
python3 -B examples/input-workers/lab.py sql --wrong-state
```

Look for `wrong revision rejected before the inventory SELECT`. A rejected input
leaves you without a report. A tier of 2 still gives you a report with a failed
rule. To recover, use the matching revision and check that the API passes again.

```bash
python3 -B examples/input-workers/lab.py sql
```

You've scored five reports from one query and seen when reuse stops.
For your own inventory, [set up a worker](/data/workers/) or
[choose where to run the work](/data/#choose-where-to-run-the-work).

## Try another handoff

The following exercises are optional. Pick any one and start from the
[checkout root](#set-up-a-local-lab).

### Pass the result to a second job

Simulate two continuous integration (CI) jobs in different directories.
The first job exports a dataset, a collection of files with a manifest
listing their hashes. The lab removes the database before the second job.

```bash
python3 -B examples/input-workers/lab.py ci
```

Look for `second checkout replayed the export without the database`.
The lab compares both jobs' scores, then damages the reader's cache.
The read fails. Look for `fresh cache restored the same scores` after
the lab retries with the original approved digest. In real CI,
[send the expected digest separately](/data/share/) through a protected channel.

### Hand the query to a worker

What if the report runs on a machine that cannot reach the database?
This exercise adds a local process to simulate a relay between the report
and a worker on another network.

```bash
python3 -B examples/input-workers/lab.py remote
```

The relay changes the attempt ID in the first reply. Seikika rejects it
and accepts the retry. Look for `2 inventory SELECTs across both attempts`.
The worker had already read the inventory before the relay changed the ID.
A matching ID links the reply to the attempt. You still need to
[authenticate the remote service](/data/workers/#dispatch-through-a-scheduler)
when crossing a network.

### Add a second portal

A federation lets a parent portal evaluate a tree of components. Both the
parent and the billing team have a connector called `inventory`. How can the
parent tell which worker to call?

```bash
python3 -B examples/input-workers/lab.py federation
```

Look for `missing child binding stopped both jobs`. The lab then assigns
separate workers to the root (`.`) and the child (`./billing`).
Check that `project:api passes at root and fails in billing`. Each portal
keeps its own result when the lab replays the data after removing both
databases. The lab controls both components. For independent teams,
[authorize each publisher](/data/trust/) before you accept its records.

### Score one file from two saved measurements

Imagine a CI job has already checked `app.py`. Look at the saved line
coverage and run the [replay exercise](https://github.com/seikika/seikika/blob/main/examples/portable-observations/smoke.py).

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

| Input | Coverage | Lint |
| --- | --- | --- |
| Original files | Pass | Pass |
| Mark line 2 as missed | Fail | Pass |
| Add a Ruff finding | Pass | Fail |

The saved counts are [observations](/operators/observations/). To see the
two `reused` events, [run the report by hand](/data/collect/#score-saved-coverage-and-lint-files-in-ci).

To carry inputs between hosts, [replay a portal tree](/data/snapshots/).
To see which calculations a running server can reuse,
[change one service](/data/changes/).
