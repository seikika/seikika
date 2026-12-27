---
"seikika": patch
---

Actions of federated child portals keep working after an upgrade replaces the `seikika` program at its path while a portal runs. On Linux their previews, runs and checks failed with `cannot start …/seikika (deleted)` until the portal was restarted. Restart the portal after an upgrade all the same, because it serves the old version until then.
