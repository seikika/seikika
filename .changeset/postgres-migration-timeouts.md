---
"seikika": patch
---

PostgreSQL store startup now limits each migration lock wait to one second and each migration statement to 30 seconds. Shorter database timeouts still apply. If a lock blocks startup, retry after the competing transaction finishes.
