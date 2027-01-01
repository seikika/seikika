---
title: Troubleshoot failed reports and repeated queries
description: Find the cause of a blocked plan, a rejected dataset, a repeated query or a server verification error. Check the repair before retrying.
availability:
  requires: [distributed-inputs]
---

Did the command produce a report?

If it did, start with the failed rule. Check the record and the source of the field it used before repeating an expensive query. If the command stopped before producing a report, look up the first error below.

- [A plan or dataset was rejected](#recover-a-rejected-read)
- [A command or query ran again](#locate-repeated-work)
- [The server logged a verification failure](#handle-a-server-mismatch)

Keep the command, build revision, expected state and digest, portal
definition and sanitized error in a private location. A **state** identifies
the inputs you intended to read. A **pin** is a digest you approved for
a specific file. Never publish a partial report.

## Recover a rejected read

### The plan won't load

If you see `expected a regular observation file within its size limit`
while using `--input-plan`, check the plan path from the report's working
directory. Check that the file exists, is a regular file and fits the
[plan limits](/data/plan/). The file check also covers observation plans.

If you see `input plan contains unknown, reserved or skipped sources`,
compare the plan with your selected connectors. Omit `seikika`,
`seikika-assessments` and [other excluded sources](/data/plan/#plan-document).
A preview can list a connector that the plan can't control.

Run the same command with `--plan-inputs`. Check the action and reason for
each source. Resolve any block before requesting a report.

### The cache entry expired

For `expired planned input`, confirm the revision and who may run the
connector. Authorize an explicit [refresh](/data/plan/#policies) on that
source. Verify the new result before approving a replacement pin.
Preview again under the original policy. Expect `reuse` for
`prefer-existing` or `require-existing` and `compare` for `observe-only`.

An expired **dataset** needs a fresh, approved export from the producer.
Copying the old files leaves their original measurement times intact.

### The worker failed

`input worker failed` can mean the worker refused the requested state.
Check the worker's protected logs, its permissions and the database
revision. Verify the [binding and expected inventory](/data/workers/)
before retrying. Expect a complete response for the new attempt.

### The dataset failed verification

| Error or symptom | First check |
| --- | --- |
| `dataset digest mismatch` | Compare the exact bytes with the expected digest. For the root, check `dataset.json` against the approved pin. |
| `dataset source state differs` | Compare `--input-state` with the revision the producer actually read. |
| Missing object | Check access and [retrieval limits](/data/origins/) for every part. |
| Publisher denied | Check the reader, publisher, route, raw fields, expiry and revocations in the [local grants](/data/grants/). |

Quarantine damaged files. Restore the approved bytes and matching portal
definitions or obtain a new authorized export. Never copy a digest from
the failed download into the job, restore a revoked key or drop a grant.

On success, look for `reused` with the approved digest. Compare fields,
scores, relationships and pending reviews. Replay can add `inputBundleSha256`
to JSON even when scores agree. If reader capabilities differ,
[check both builds](/data/compatibility/).

## Locate repeated work

### Tests or queries ran twice

- **Coverage or lint ran again.** Check the observation trace for the
  connector and subject. [Require the approved packets](/data/collect/)
  and look for `reused` for each source.
- **Two reports queried the same table.** Compare task IDs in both previews.
  A new revision or changed procedure can require a new query. If the
  tasks match, check the policies and the actual `--input-cache` paths.
  Jobs on different hosts can [share an export](/data/share/).
- **A retry queried again.** Match each reply to its attempt. A worker
  may have finished before the relay lost or changed its reply. Cancel
  abandoned jobs and [retry with a fresh attempt](/data/workers/).
- **A child command ran on a cache hit.** Check which connectors the plan
  covers. [Replay a complete tree](/data/snapshots/) for an offline reader.

### Results changed during comparison

For `input drift`, compare record order, exact values and observation
times. Reconcile the difference and repeat [comparison mode](/data/plan/).
Equal scores alone can't establish agreement.

### The server still reads all inputs

Each server refresh reads a complete snapshot. Profile store reads separately.
[Server verification](/data/refresh/) measures which calculations can be reused.

## Separate collection from scoring

To reproduce both outcomes locally, start at the checkout root with
[the lab prerequisites](/data/learn/#set-up-a-local-lab). Run each command
separately in interactive Bash.

### Report exists but a rule failed

```bash
python3 -B examples/input-workers/lab.py sql --tier 2
```

```text
sql: project:api tier 2 fail, project:web tier 2 fail
```

The worker returned both rows. Neither project meets the tier 1 rule.

### No report and exit 2

```bash
python3 -B examples/input-workers/lab.py sql --wrong-state
```

The lab explains the refusal. The CLI itself reports `input worker failed`.

```text
sql: wrong revision rejected before the inventory SELECT (exit 2)
Retry without --wrong-state to use the matching revision.
```

Repeat `python3 -B examples/input-workers/lab.py sql` and confirm the API
passes. To see two queries produce one accepted result, try the
[relay exercise](/data/learn/#hand-the-query-to-a-worker).

## Handle a server mismatch

If logs contain `incremental verification failed`, the server uses full
recomputation until restart. Keep it on `full` while investigating.
Replay the same edits in isolation and compare local fields, incoming
relations, global results and permission removals. Return to
[verification](/data/refresh/) only after resolving the discrepancy.

If `incremental` mode already published suspect permissions, isolate
consumers and [recover the shared publication](/data/refresh/#recover-after-a-suspected-incorrect-publication)
before restoring access.
