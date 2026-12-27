---
"seikika": patch
---

`seikika serve --detach` returns once the portal has read its entities, not only once it answers. On a new database a token used right away no longer gets HTTP 403 `identity-unmapped`. It waits at most 15 seconds, and says so if a connector still reads. `/readyz` counts those connectors under `connectors.reading`.
