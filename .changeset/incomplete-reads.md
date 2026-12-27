---
"seikika": patch
---

`/metrics` has `seikika_connector_incomplete_read`, which is 1 while the last read of a kind left something out, such as a catalog file with an error. `ops/alerts` has a rule for it, `SeikikaSourceIncomplete`. Such a read does not count as failed, so `SeikikaSourceFails` does not report it.
