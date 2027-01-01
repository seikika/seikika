---
title: Input plan and cache reference
description: Look up report input policies, source selectors, cache keys, pins, freshness checks and the JSON actions in a collection preview.
availability:
  requires: [distributed-inputs]
---

Use `seikika report --input-plan FILE` to choose a collection method for each connector. For instance, one source might need a fresh read while another can reuse records. Check `seikika report --help` first. The option is experimental.

Three documents have similar names. Check the `format` field.

- `seikika.inputs/1` is the input plan. It sets a collection policy for each source.
- `seikika.plan/1` is the [observation plan](/data/formats/#observation-plan).
  It selects the measurements that `--observations` accepts.
- `seikika.input-plan/1` is the [preview](#preview-and-events) the CLI prints.
  It lists proposed actions. You can't pass it back as a plan.

Keep input plans and caches private to one trusted installation.
See [Reuse a local inventory](/data/collect/#reuse-a-local-inventory-across-reports)
for setup and the [planner implementation](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/planner.rs)
for the selection rules. To transfer records, [export a dataset](/data/share/).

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
and the [Rust coverage pilot](https://github.com/seikika/seikika/tree/main/examples/evidence-replay).
The CLI also rejects `-o standard`. The planner can't verify portal
identities or report publishers. If the portal requires either check,
keep it in place and use your existing workflow.

## Choose the state

Use a nonempty scheme of ASCII letters, digits or hyphens, then `:` and a
nonblank value. The full string can contain up to 1,024 bytes and no control
characters. For example, `sql:inventory-17` can identify a specific database
snapshot. For [dataset export and replay](/data/formats/), the scheme
must be `git`, `tree`, `sql`, `image`, `window` or `publication`.

The operator supplies this value. The CLI can't detect changes to your
database, ignored files, environment, build options, tool versions or access
scope. Include all relevant inputs in the state or procedure revision.
Keep secrets out of both.

The state covers all selected sources. The procedure describes one source's
work. In the [SQLite example](/data/learn/#change-a-project-tier), changing
the API tier changes `sql:inventory-17` to `sql:inventory-18`. The query
stays the same. A change to the query itself needs a new `procedure`.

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

### Which connectors belong in the plan?

List each selected connector exactly once. The default policy applies to
listed sources that omit `policy`. An extra, duplicate or missing source
blocks the whole plan.

- Omit skipped and reserved connectors, `builtin:federation`,
  runner inspections and connectors in components supplied by a store.
- Include a [worker binding](/data/protocol/#binding-file) for each selected
  remote connector, even on a cache hit.

For example, the local inventory preview can list `inventory`, `seikika`
and `seikika-assessments`. Only `inventory` belongs in the plan. The other
two are reserved and can still run unless you skip them.

## Policies

Every policy except `live` requires `--input-cache`. A cache entry
(slot) holds one measurement for one task. A hit means the entry is valid.
A miss means the entry is absent and the plan specifies no digest.

| Policy | Hit | Miss |
| --- | --- | --- |
| `live` | Run | Run |
| `prefer-existing` | Reuse | Run and save |
| `require-existing` | Reuse | Stop |
| `observe-only` | Compare | Stop |
| `refresh` | Run and replace | Run and save |

Only `prefer-existing` on a miss and `refresh` write to the cache.

A missing pinned file, wrong digest, corrupt entry, future timestamp or
expired measurement stops any policy that reads the cache. This includes
`prefer-existing`.

`live` and `refresh` ignore existing entries and reject a pin. To renew an
expired measurement, authorize an explicit
`refresh` without a pin. Verify the result and update any pins before reuse.

The `observe-only` policy appears as `compare` in the preview. It runs
the source and compares the serialized records, including order, explicit
row times and signed zeros. Any difference stops the report with
`input drift`. An equal score alone can't satisfy this check.

A policy covers only the named source. Even a JSON report can run public
child report commands, read assessments and evaluate built-in sources. For
an offline reader use a complete [snapshot](/data/snapshots/).

## Task identity and storage

The task ID covers the component definition, input state, tree mode,
component path, connector name, procedure and expected inventory. The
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

A successful preview prints `seikika.input-plan/1` with the component count
in `components`, skipped names in `skipped` and one entry per source in
`sources`. Each entry includes `component`, `action` and `reason`.

- A connector entry includes `connector`, the task ID in `task` and a
  `worker` boolean indicating whether a binding exists. A null `task`
  means the input plan does not control that source.
- A public report entry identifies the source in `publication`.

| Action | Meaning |
| --- | --- |
| `run` | Collect live data or fill a missing slot. |
| `compare` | Run the source and stop if the records differ from the cache. |
| `refresh` | Run the source and create or replace the cache entry. |
| `reuse` | Use a verified slot or snapshot. |
| `store` or `fixtures` | Read the component store or local fixtures. |
| `read` | Read a public report source. |
| `skip` | Leave an ordinary remote push connector idle. |

A blocked preview returns exit 2. With the plan above and an empty cache,
the child stops the plan even though the root could run.

```json
{
  "blocked": true,
  "format": "seikika.input-plan/1",
  "reason": "./api tests: missing required input"
}
```

Earlier argument errors can appear on standard error instead.

After an authorized `refresh`, the same plan with `require-existing`
allows reuse while the entry remains valid. The root still has action
`run`. This entry
from `sources` shows the child's decision. Your task ID will depend on
your portal definition and inputs.

```json
{
  "component": "./api",
  "connector": "tests",
  "action": "reuse",
  "reason": "verified local measurement",
  "task": "41368664276b064c1ba542dcbdd3cb903c6fab5560b87d0f2134d49c1afc844e",
  "worker": false
}
```

### Which digest identifies the cache entry?

During collection, the CLI writes `input` decisions and these events to
standard error. Each `sha256` covers different bytes.

| Event | Bytes covered |
| --- | --- |
| `input-stored` | Cache file. Use this digest for the source's `sha256` pin. |
| [`input-worker`](/data/protocol/#receipts-and-errors) | Raw reply from a worker |
| `dataset` with `outcome` set to `exported` | [Root manifest](/data/formats/#portable-dataset) in `dataset.json` |

See [Troubleshooting](/data/diagnose/) for recovery steps.
