---
"seikika": minor
---

An administrator can accept a removal that the portal holds back. When a read leaves out 90% or more of a kind, the portal keeps the records, as before. `seikika connector resync CONNECTOR --kind KIND` reads the kind again and says how many are kept, and `--accept-removals COUNT` removes up to that many. `GET /v1/connectors` lists held removals under `held_removals`, and `POST /v1/connectors/{name}/resync` is the same for scripts. `/metrics` counts them in `seikika_connector_held_removals`, **Operations** has a button to accept them, and `ops/alerts` has a rule for it, `SeikikaRemovalsHeld`.
