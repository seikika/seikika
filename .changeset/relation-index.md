---
"seikika": patch
---

Repeated graph and entity reads reuse relation lookups within a snapshot. The first read builds the lookups it needs, and each read still checks the caller's permissions.
