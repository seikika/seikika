# Plan input collection

**Status — Experimental collection in builds with `--input-plan`.** The box keeps the
controller file, worker protocol and local cache private to the build.
Check [which versions support each handoff](data-maintenance.md) before
moving a job.

Two processes that evaluate the same checkout can share a connector measurement. Each
report still maps records, evaluates rules and resolves federation with its own portal.
Without a plan, collection defaults stay unchanged.

## Try one connector

Create an empty private cache directory outside the web root. Save this plan as
`plan.json` for a portal whose only user connector is `tests`. It returns one
`crate` record with external ID `crate:core`.

```json
{
  "format": "seikika.inputs/1",
  "policy": "prefer-existing",
  "sources": [
    {
      "component": ".",
      "connector": "tests",
      "procedure": "coverage.v1",
      "maxAgeSeconds": 300,
      "expected": {"crate": ["crate:core"]}
    }
  ]
}
```

```sh
seikika report . --input-plan plan.json --input-state tree:abc \
  --input-cache cache --plan-inputs
```

The preview emits JSON without locks, jobs or writes. Omit `--plan-inputs` to run.
Inspect the task hash and decision on stderr. Repeat to see reuse. For a tree, use
`--tree` and list every selected user connector under its component path. A source
can override the default policy.

| Policy | Valid measurement | Missing measurement |
| --- | --- | --- |
| live | Collect without reading or updating the cache | Collect |
| prefer-existing | Reuse | Collect and save |
| require-existing | Reuse | Stop |
| refresh | Collect and replace | Collect and save |
| observe-only | Compare the ordered live records and stop on drift | Stop |

A stale or invalid entry blocks reuse. Request refresh explicitly. An optional
`sha256` pins the whole cache file. Missing pins on disk also block fallback.
Use exact external IDs per declared kind, including empty lists. Age applies to
collection and any supplied observation clocks. Export preserves the oldest capture
time. A local live route only needs the component and connector.
For delegated routes, supply the procedure, age and inventory even in live mode.
See the [worker example](../../examples/input-workers/README.md).

## Boundaries

The operator owns the plan, state and cache. Include source revisions, environment,
credentials scope and tool versions in the state or procedure. A hash checks integrity
inside this trust boundary. Keep the directory private and use a local filesystem
with file locks and atomic rename. Concurrent writers serialize across the directory.
Each slot commits separately. Remove obsolete entries when no reports are running.

Reserved and generated sources, assessment documents and public report sources
remain local to the controller. A reuse requirement covers the listed connectors
only. For fully offline consumption, replay a pinned dataset. Store snapshots keep
records, native objects and reviews together. The cache never substitutes one part
of a snapshot. Roll back by dropping the planner flags.

## Sources

- [Planner](../../crates/seikika-cli/src/report/bundle/planner.rs)
- [Concurrent collection and failure tests](../../crates/seikika-cli/tests/input_planner.rs)
- [Worker response and replay tests](../../crates/seikika-cli/tests/input_workers.rs)
