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
