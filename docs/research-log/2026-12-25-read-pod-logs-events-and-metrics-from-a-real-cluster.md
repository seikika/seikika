---
date: 2026-12-25
---

# Read pod logs, events and metrics from a real cluster

**Question.** Do the connector's live reads work against a real API server, and does anything a container
printed reach someone who may not read its logs?

**Setup.** k3s v1.34.1+k3s1 in Docker on the development machine, one node, with its bundled metrics
server and the objects of [examples/kubernetes/cluster](../../examples/kubernetes/cluster). `runc` was
wrapped as in the [earlier trial](2026-12-25-read-a-kubernetes-clusters-workloads-into-a-portal.md).

| Check | Result |
|---|---|
| `scripts/kubernetes-acceptance.sh` against k3s with `read-only.yaml` and `logs.yaml` | Passed |
| The same with `read-only.yaml` only | Stopped at the first log, as it should: the portal answered that the token may not read pod logs |
| The same against the stand-in | Passed |
| A component's page in Chromium at 1100 and 390 pixels | Events, CPU, memory and the crashed container's log were shown |

**A real leak path.** `payments-api` has a liveness probe that prints `canary-probe-output` and fails.
k3s 1.34.1 put that output in the event: `Liveness probe failed: canary-probe-output`. A reader without
the logs' facet gets `Liveness probe failed` and `withheld: true`.

**The previous run may be gone.** For a container in a crash loop, k3s sometimes answered `previous=true`
with HTTP 400, although the pod's status had a `lastState`. The page then says there is no earlier run.

**The recording.** `crates/seikika-connector-kubernetes/tests/fixtures/k3s-1.34.1.json` was recorded again
from this cluster, now with events, pod metrics and three logs.

**Not checked.** EKS, GKE and AKS, clusters with thousands of pods or events, and a metrics API other than
metrics-server.
