---
date: 2026-12-09
---
# Independent sessions using the action playground

Three independent agent sessions operated real Chromium through visible controls. They had the page URL and tasks, no source, answer key or implementation conversation. The first two saw only the repository example.

1. The first reader verified the merged fix, recovered from a 601-second-old preview and a stale approval, and correctly reported that another maintainer cleared the finding while the unmerged run stayed proposed. The revision number changed after editing, but the effect text did not. The page now names the changed contact and separates the finding from attribution.
2. A fresh reader identified both contacts, the reason for rejecting the change, zero dispatches before fresh approval, and the difference between the independent fix and the merged proposal. The history now retains the before and after effect descriptions.
3. The third reader completed the repository, database and rollback paths. They also found a false positive: deploy v41, change the requested release to v40, approve again, finish the job, supply health and refresh. The simulator had accepted the v41 deployment. Deployment and probe observations now identify the requested revision. The same reader used fresh browser contexts to confirm that an old deployment or an old health probe leaves v40 verifying until the corresponding v40 observation arrives. Both histories have automated regression tests.

These are usability observations from agent sessions. The [local reproduction guide](../../examples/action-playground/README.md) identifies the separate assertions exercised in the browser, in the quick local loop, and against native services.


The independent code review found that the first native fixture could pass its partial-evidence assertion before verification read the snapshot. It also combined two services on one entity and represented workload access with a flag. The revised fixture submits checkout and payments actions against distinct entities. It holds incomplete evidence through a terminal deadline, compares the verifier’s snapshot with the ingested observation, and grants read access to a restricted PostgreSQL role for the positive database case. The revised local PostgreSQL suite passed both negative and positive paths.

## Replaying the served lifecycle

Moving the browser to the production Rust run record exposed two differences in the teaching model. A Git proposal goes to branch review directly. A stale final approval is recorded before re-preparation fails, leaving a failed run with zero executor calls. The public examples now show that ordering.

A fresh Chromium session completed all three examples and then tried a merged, cancelled proposal a second time. The first implementation carried the prior proposal’s merge indicator into the next attempt. The new host keeps the base revision across attempts and associates merge evidence with the individual proposal. The journal retains both attempts. The [live histories](../../examples/action-playground/histories.json) include retries after an actual Git merge and after an independent repair.

The final replay matched 22 histories at 139 checkpoints across the native HTTP server and the WebAssembly host in Chromium. Twenty-one histories ran in the default suite. The separate expiry case waited 601 seconds after a real preview and received HTTP 409 with no admitted run and no executor receipt. The replay matched the reviewed database class or rollback release to the actual executor call, as well as the resulting verification evidence. For Git it read the proposal from the bare origin and matched the branch, parent commit, patch, file contents and run trailers against the reviewed change. Changing the contact in both the preview and the recorded run still failed the comparison against the delivered commit. A negative control pinned the native rollback condition to v41 while the requested v40 was deployed and healthy. The comparison caught the wrong condition at checkpoint nine.

The browser retest also checked the visible controls. An independent repair cleared the finding without verifying the proposal. The database stayed in verification without a binding. A passing health sample for the requested release needed a matching deployment. For Git retries, an already-correct base produced no new proposal, while a different independent repair required fresh merge evidence.
