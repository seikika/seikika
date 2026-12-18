---
title: Find out why a report stopped or ran twice
description: Trace a missing result, an extra query, a rejected transfer or a stale score to the step that made the decision.
availability:
  requires: [distributed-inputs]
---

Start with the first failed step. Preserve the command, CLI revision,
source state, expected digest, portal definition and sanitized error.
Keep raw traces and datasets private. Never publish a partial report.

## Separate collection from scoring

Try both outcomes in a trusted checkout with [the lab prerequisites](/data/learn/#set-up-a-local-lab).
Run the commands separately in interactive Bash.

```bash
python3 -B examples/input-workers/lab.py sql --tier 2
```

```text
sql: project:api tier 2 fail, project:web tier 2 fail
```

The report exists. Check the mapping, field provenance and rule before
rerunning the query. Now request the wrong state.

```bash
python3 -B examples/input-workers/lab.py sql --wrong-state
```

```text
sql: wrong revision rejected before the inventory SELECT (exit 2)
Retry without --wrong-state to use the matching revision.
```

This time there's no score. Check the transaction or revision the worker
actually read. Repeat `python3 -B examples/input-workers/lab.py sql`
and confirm the API passes at tier 1.

## Locate repeated work

| Symptom | Check first | Recovery |
| --- | --- | --- |
| Test or lint runs again | Inspect the observation trace for the connector and subject | [Require the verified packets](/data/collect/) and check skip selections |
| Two reports issue two SQL queries | Compare `--plan-inputs` task IDs, then check the plan and resolved `--input-cache` paths | Fix a changed procedure or state, or [share an export](/data/share/) across hosts |
| Comparison stops with `input drift` | Compare record order, exact values and row clocks | Reconcile the difference before leaving [comparison mode](/data/plan/) |
| A retry queries again | Match the attempt on each worker reply | Fix the relay, cancel abandoned jobs and [retry with a fresh attempt](/data/workers/) |
| A child command runs despite a cache hit | Check which connectors the plan covers | [Replay a complete tree](/data/snapshots/) to isolate the reader |
| A server still reads all inputs | Check whether the cost is SQL or expression evaluation | Profile the store for queries and use [server verification](/data/refresh/) for expressions |

Reproduce a relay failure without a remote account.

```bash
python3 -B examples/input-workers/lab.py remote
```

Expect two inventory queries. The controller rejects the changed attempt
and accepts the retry. A single accepted result can cost two executions.

## Recover a rejected read

1. **Check the contract.** Compare [both CLIs](/data/compatibility/),
   portal bytes, included packages, selected components and expected IDs.
   Restore the correct definition or produce a new complete export.
2. **Check the pin and age.** Compare exact bytes against the independently
   approved digest. Quarantine corrupt entries. On expiry, authorize fresh
   collection at the source. [Refresh](/data/plan/) only after confirming
   the desired state. Copying old bytes never makes them fresh.
3. **Check retrieval.** Confirm that the reader can fetch every referenced
   object within the [origin limits](/data/origins/). Test with a new
   private cache to distinguish missing objects from warm hits.
4. **Check authorization.** Compare publisher, reader, route, raw fields,
   expiry and revoked keys against the [local grants](/data/grants/).
   Obtain current approvals and fresh signatures.
   Never restore a revoked key or omit required grants to retry.
5. **Check the result.** Compare the intended fields, scores, relationships
   and pending reviews with the producer's results. Replay can add
   `inputBundleSha256` to JSON even when scores agree.

## Handle a server mismatch

If logs contain `incremental verification failed`, the server uses full
recomputation until restart. Keep it on `full` while investigating.
Replay the same edits in isolation and compare local fields, incoming
relations, global results and permission removals. Return to
[verification](/data/refresh/) only after resolving the discrepancy.

If `incremental` mode already published suspect permissions, isolate
consumers and [recover the shared publication](/data/refresh/#recover-after-a-suspected-incorrect-publication)
before restoring access.
