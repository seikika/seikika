---
"seikika": minor
---

A component's page shows what it runs in Kubernetes: each workload's state, pods and problems. Add the new kubernetes connector for each cluster. It needs list access only and reads no Secrets or logs. Catalogs that carry Backstage's Kubernetes annotations work unchanged through the Backstage package. Start from `examples/kubernetes`.
