---
"seikika": minor
---

A component's page shows the events and the current CPU and memory use of its Kubernetes workloads, read from the cluster when someone opens them. It can also show pod logs. Logs are off until you set `logs` in the kind's `workloads` rule, or `workloadsLogs` in the Backstage package, and let the connector read `pods/log`. The portal stores none of these. Apply `read-only.yaml` again to let the connector read events and metrics. Connectors can answer questions of their own with the new `read` command.
