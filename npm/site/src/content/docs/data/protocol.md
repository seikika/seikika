---
title: Input worker protocol
description: Look up the binding file, job, result, deadlines and validation checks for a single report worker dispatch.
availability:
  requires: [distributed-inputs]
---

For each job, `seikika report --input-workers FILE` starts a trusted local command. The command reads one JSON job and returns one complete result. To configure the command and try a query, see [Run a query on a worker](/data/workers/).

Check `seikika report --help` for this experimental option. Keep the command
and CLI on compatible builds. The `/1` suffix identifies the message format
within this experiment. To transfer records privately between installations,
use a [portable dataset](/data/formats/#portable-dataset).

## Binding file

`--input-workers FILE` requires `--input-plan FILE`. The
[worker map](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/workers.rs)
must be a regular file up to 1 MiB. Its JSON object requires
`"format": "seikika.workers/1"` and a nonempty `bindings` array.
Duplicate keys and extra fields fail validation. Each object in the array
requires exactly these fields.

| Field | Value |
| --- | --- |
| `component` | Component path from the [input plan](/data/plan/), such as `.` or `./billing`. |
| `connector` | Exact connector name in that component. |
| `issuer` | Operator's label for the expected producer. |
| `command` | Array of strings. The first names a program and can't be blank. No string can contain a null byte. |
| `timeoutSeconds` | Integer from 1 to 3,600 for one dispatch. |

`issuer` and the source's `procedure` each take 1 to 128 ASCII characters.
Use letters, digits or `. _ - : / @` without spaces. Even with `live`, the
plan must give a positive `maxAgeSeconds` and a nonempty `expected` map.
Each declared kind needs a list of unique external IDs. A list can be empty.

A binding must match exactly one planned source. Duplicate or unused
bindings block the entire tree before dispatch. A remote connector needs
a binding unless a store supplies its component or you skip it.

For an in-image connector, the bound command collects records in place of
the connector. If the command fails, the report stops. A cache hit can
avoid starting the command but still needs the binding to reproduce the
same task ID.

## Process and framing

The [dispatcher](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/workers/dispatch.rs)
starts the program directly without shell expansion. The command inherits
the CLI's working directory and permissions. The CLI clears the environment
and restores only `PATH` if present. Use a trusted path and keep credentials
out of arguments.

| Channel | Contents |
| --- | --- |
| Standard input | One compact UTF-8 JSON job, newline, then end of file. |
| Standard output | One UTF-8 JSON result, up to 16 MiB including whitespace. Close the stream and exit zero. |
| Standard error | The CLI discards it. Keep diagnostics in a protected log. |

The deadline starts after launch. It covers delivery of the job, reading
the reply and process exit. On Unix the dispatcher tries to kill the local
process group after the exchange, even on success. Detached children or
remote jobs can survive. Use leases and cancellation in the scheduler.

## Job and result

The [receiver](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/workers/protocol.rs)
checks the entire reply against the request.

- Echo the complete job from standard input in `job`, including the
  `attempt` for this dispatch. A retry gets a new `attempt`.
- Return exactly the records listed in `job.expected`. The historical
  example below requests only `project:api`. Its timestamps would fail a
  current freshness check.

The [standalone worker test](https://github.com/seikika/seikika/blob/main/examples/input-workers/demo.py)
requests both `project:api` and `project:web`. Even with current times, the
reply below would fail that test because the job and record list differ.

```json
{
  "format": "seikika.input-result/1",
  "job": {
    "format": "seikika.input-job/1",
    "task": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    "attempt": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "state": "sql:inventory-17",
    "issuer": "warehouse",
    "procedure": "project-tiers-v1",
    "portal": "org",
    "component": ".",
    "connector": "inventory",
    "expected": {"project": ["project:api"]}
  },
  "status": "complete",
  "observed": 1767268820,
  "records": [{
    "type": "record",
    "kind": "project",
    "externalId": "project:api",
    "data": {"name": "api", "tier": 1},
    "observed_at": "2026-01-01T12:00:00Z"
  }]
}
```

Use exactly these envelope fields. The CLI rejects duplicate keys, extra
result fields, partial status and any change to the parsed job. Keep array
order when echoing the job. The [JSON reader](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/dataset/io/strict.rs)
allows up to 64 nested objects or arrays. Integers must fit a signed or
unsigned 64-bit value. Use strings for larger identifiers.

| Job value | Source and lifetime |
| --- | --- |
| `task` | Stable [task ID](/data/plan/#task-identity-and-storage) for the same effective inputs and binding. |
| `attempt` | Fresh identifier for this dispatch. A retry gets a new value. |
| `state` | Operator's `--input-state`. The worker must verify it against the data. |
| `issuer` | Worker binding. Check the actual producer independently. |
| `portal` | Portal name from the component's manifest. |
| `component`, `connector`, `procedure`, `expected` | Planned source and full inventory. |

`task` and `attempt` each contain 64 lowercase hexadecimal digits. The CLI
uses them to match the reply to the request. They can't authenticate a
caller, prove the origin of a result or guarantee that a query ran only once. The adapter must authorize the request and
authenticate any remote connection.

## Records and clocks

Each element of `records` requires exactly the five fields in the example.
Use `type` equal to `record` and an object for `data`. The
[connector schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/connector-messages.schema.json)
defines valid kinds and external IDs. Return every expected pair of kind and
external ID exactly once. Omit control messages, deletes and extensions.
A complete empty result still needs `records: []` and the snapshot time.

- `observed` gives the original snapshot time in integer Unix seconds.
- `observed_at` gives each original row time in UTC to the whole second,
  as `YYYY-MM-DDTHH:MM:SSZ`.
- A row can't be newer than the snapshot. The snapshot can't be in the
  future. Both must fall within `maxAgeSeconds` of the reader's clock.
  The CLI checks the oldest time again when collection finishes.

In the example, the worker measured the row at 12:00:00 UTC and captured
the snapshot at 12:00:20 UTC on January 1, 2026. The reader checks the age
of the older time, 12:00:00 UTC, when reusing the result. Preserve both
times during transfer and retry.

## Receipts and errors

After accepting a reply, the CLI emits `input-worker` on standard error.
The event includes `task`, `attempt`, `issuer`, `component` and `connector`.
It also gives the record count in `records` and the oldest Unix time in
`oldest`. Other sources and report checks can still fail after this receipt.

| Event | What `sha256` covers |
| --- | --- |
| `input-worker` | Exact bytes of the worker reply |
| `input-stored` | Cache file. Use this digest for the [input plan pin](/data/plan/#plan-document). |

A nonzero worker exit, timeout, oversized output, mismatched job, invalid
record or stale time stops the report with exit 2. Check the worker's
protected log and [diagnose the failed stage](/data/diagnose/) before retrying.
