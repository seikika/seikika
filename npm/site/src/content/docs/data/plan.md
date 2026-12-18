---
title: Input plan and cache reference
description: Look up report input policies, source selectors, cache keys, pins, freshness checks and the JSON actions in a collection preview.
availability:
  requires: [distributed-inputs]
---

The experimental [report planner](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/planner.rs)
selects how to get each connector's records. Keep plans and caches private
to one trusted installation. Use a [dataset](/data/formats/) for interchange.
For a complete example, see [Reuse test results and connector records](/data/collect/).

## Report flags

| Flag | Effect |
| --- | --- |
| `--input-plan FILE` | Applies per-source policies. Requires `--input-state`. |
| `--input-state SCHEME:VALUE` | Identifies the effective inputs for the whole selection. |
| `--input-cache DIR` | Uses an existing private directory for local reuse. Requires a plan. |
| `--input-workers FILE` | Binds named sources to [trusted commands](/data/protocol/). Requires a plan. |
| `--tree` | Includes local child portals. |
| `--skip NAMES` | Omits these comma-separated connector names throughout the tree. |
| `--plan-inputs` | Prints a JSON preview. Works with or without a plan. |

A planned report can also [capture private inputs](/data/snapshots/) or
[export a dataset](/data/share/). `--input-stores` requires one of these
outputs and excludes `--skip`. Each store supplies a whole component.

Use a read-only report. A plan excludes replay, fixtures, `--observations`,
`--dataset-plan`, `--cache`, `--against`, baseline changes, connector overrides
and the internal pilot. The CLI also rejects `-o standard`. The planner can't attest portal identities or report
source publishers. Keep those checks in place and use your existing workflow
if the portal declares either.

## Choose the state

Use a nonempty scheme of ASCII letters, digits or hyphens, then `:` and a
nonblank value. The full string can contain up to 1,024 bytes and no control
characters. For example, `sql:inventory-17` can identify a specific database
snapshot. For [dataset export and replay](/data/formats/), the scheme
must be `git`, `tree`, `sql`, `image`, `window` or `publication`.

The operator supplies this value. The CLI can't detect changes to your
database, ignored files, environment, build options, tool versions or access
scope. Include all relevant inputs in the state or procedure revision.
Keep secrets out of both. For a tree, bind the state to all selected sources.

## Plan document

`--input-plan` reads a regular JSON file up to 4 MiB. Use unique keys, no
unknown fields and no null source fields. Limit nesting to 64 objects or
arrays. The root requires `format` set to
`seikika.inputs/1`, a default `policy` and a `sources` array.

```json
{
  "format": "seikika.inputs/1",
  "policy": "require-existing",
  "sources": [
    {"component": ".", "connector": "inventory", "policy": "live"},
    {
      "component": "./api",
      "connector": "tests",
      "procedure": "unit-tests-v3",
      "maxAgeSeconds": 900,
      "expected": {"suite": ["suite:unit"], "failure": []}
    }
  ]
}
```

Here the local inventory runs on every report. The child needs a cached
`suite:unit` record and zero failure records. If the job can discover new
failures, choose a stable subject like a suite and put its findings in the
record data. A changing set of IDs requires an independent inventory.

| Source field | Meaning |
| --- | --- |
| `component` | Required. Use `.` for the root or join component keys as in `./api/team`, regardless of directory names. |
| `connector` | Required. Exact connector name in that component. |
| `policy` | Overrides the default for this source alone. |
| `procedure` | Nonblank revision of the work and how it produces records. |
| `maxAgeSeconds` | Positive integer age limit in seconds. |
| `expected` | Every declared record kind mapped to a list of unique external IDs. Use the connector IDs before portal mapping. An empty list requires zero records of that kind. |
| `sha256` | Optional pin for the exact cache file. Use the lowercase SHA-256 from `input-stored`. |

All policies except local `live` require `procedure`, `maxAgeSeconds` and
`expected`. The planner checks an explicit inventory even for local `live`.
Every worker needs all three fields and has
[additional constraints](/data/protocol/).

List each selected connector exactly once. Omit skipped and reserved connectors,
`builtin:federation`, `builtin:workspace` and connectors in store components.
An extra, duplicate or missing entry blocks the whole plan. For a selected
remote connector, supply a worker even on a cache hit.

## Policies

Every policy except `live` requires `--input-cache`. A slot holds one
measurement for one task.

| Effective policy | Valid slot | Absent slot without a pin | Writes |
| --- | --- | --- | --- |
| `live` | Ignore and run | Run | None |
| `prefer-existing` | Reuse | Run | Fill a missing slot |
| `require-existing` | Reuse | Stop | None |
| `observe-only` | Run and compare | Stop | None |
| `refresh` | Ignore and run | Run | Replace or create |

`live` and `refresh` reject a pin. When a policy reads a slot, a missing
pinned file, wrong digest, corrupt file, future time or expired measurement
stops collection. To renew an expired measurement, authorize an explicit
`refresh` without a pin. Verify the result and update any pins before reuse.

`observe-only` compares the serialized records, including order, explicit
row times and signed zeros. Any difference stops the report with
`input drift`. An equal score alone can't satisfy this check.

A policy covers only the named source. Even a JSON report can run public
child report commands, read assessments and evaluate built-in sources. For
an offline reader use a complete [snapshot](/data/snapshots/).

## Task identity and storage

The task ID covers the component definition, input state, tree mode,
component key, connector name, procedure and expected inventory. The
definition includes manifest and included file bytes, package hashes and
review source keys. Changing ID order in the inventory can change the task.
Worker tasks also include the portal name and full binding, down to command
arguments and timeout.

The policy, age limit and pin can change without changing the task. The
reader applies the current checks each time. It checks freshness again at
the end of collection. A local slot uses the capture start and checks any
explicit row times too. A worker slot uses the oldest original time.

The cache uses a directory lock during collection. Each serialized slot can
hold up to 32 MiB. Writes replace individual files atomically. An error on
a later write can leave earlier files in place. Restrict access and manage
retention yourself. A checksum detects damage. Anyone able to rewrite the
cache can also change that checksum.

## Preview and events

`--plan-inputs` starts no jobs, takes no cache lock and writes no files.
It validates local replay inputs but can't fetch remote datasets or preview
export from pinned observation packets. Omit report output paths, baseline
and CI gate flags. The preview reserves nothing. The next run checks again.

A successful preview prints `seikika.input-plan/1` with `components` (count),
`skipped` (names) and `sources`. Each source gives a component, action and
reason. Connector entries include `connector`, `task` (null outside the plan)
and `worker` (whether a binding exists). A public report entry names a
`publication` instead.

| Action | Meaning |
| --- | --- |
| `run` | Collect live data or fill a missing slot. |
| `compare` or `refresh` | Collect and check for drift or replace a slot. |
| `reuse` | Use a verified slot or snapshot. |
| `store` or `fixtures` | Read the component store or local fixtures. |
| `read` | Read a public report source. |
| `skip` | Leave an ordinary remote push connector idle. |

A blocked preview returns exit 2. With the plan above and an empty cache,
the child stops the plan even though the root could run.

```json
{"blocked":true,"format":"seikika.input-plan/1","reason":"./api tests: missing required input"}
```

Earlier argument errors can appear on standard error instead. During
collection, standard error carries `input` decisions, `input-worker` receipts and
`input-stored` cache digests. Only the last supplies the cache pin.
See [Troubleshooting](/data/diagnose/) for recovery steps.
