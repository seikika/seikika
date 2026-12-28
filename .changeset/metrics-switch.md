---
"seikika": patch
---

`SEIKIKA_METRICS_PROMETHEUS=false` turns `GET /metrics` off, and the path answers 404. Until now the variable was read and had no effect.
