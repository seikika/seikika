---
"seikika": patch
---

`seikika assess check --queue` no longer runs connectors that no rubric reads, as the plain check already did. With `--with-briefs`, it still runs them, because a brief can include their facts. It first names them and prints the `--skip` option that leaves them out. Campaign queues run every connector as before.

`seikika assess check --rubric` no longer reports valid assessments of other rubrics as invalid because it left out the connector behind their subjects. It can run more connectors than before. A run manifest now records the connectors a check left out as skipped.
