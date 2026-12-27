---
date: 2026-12-25
---

# Read a Kubernetes cluster's workloads into a portal

**Question.** Does a component's page show what it runs in a real cluster, from its Backstage
annotations, with a token that can only list, and without a value that a container was given or
printed?

**Setup.** k3s v1.34.1+k3s1 in Docker on the development machine, one node, with the objects of
[examples/kubernetes/cluster](../../examples/kubernetes/cluster) and a token of its `seikika-reader`
service account. Seikika built from this branch, served without a database.

| Check | Result |
|---|---|
| `scripts/kubernetes-acceptance.sh` against k3s, over TLS with the cluster's own authority | Passed |
| The same script against the stand-in API server, as CI runs it | Passed |
| The token lists pods | HTTP 200 |
| The token lists Secrets, ConfigMaps, events, namespaces or nodes, reads one Secret or a pod's log, or deletes a pod | HTTP 403 for each |
| Conformance kit | 17 passed, 0 failed |
| `payments`, by `kubernetes-id` | A healthy deployment with its service, ingress and autoscaler, a crash loop, and a cron job |
| `ledger`, by label selector and namespace | A healthy stateful set, and a deployment whose Secret is missing |
| A Backstage catalog with the annotations, through the `backstage` connector and package | The same three workloads as `payments` |
| `canary-` values in an environment variable, an annotation, a Secret and a container's output | In no answer, log or state file |
| Component page in Chromium at 1280 and 390 pixels | Rendered, no sideways scroll |

**A real leak, avoided.** With `terminationMessagePolicy: FallbackToLogsOnError`, k3s returned the
crashed container's log line in the pod's `lastState.terminated.message`. The connector drops that
field.

**What the setup changed.** The machine's kernel refuses a negative `oom_score_adj`, so pods started
only after `runc` inside the k3s container was wrapped to use 0. Images were loaded from the host.
Neither affects what the API server returns.

**Not checked.** EKS, GKE, AKS or any managed cluster. The connector running in a pod with its mounted
token: a replaced token file is covered by a test, and the in-cluster address and paths come from
Kubernetes' documentation. Clusters with thousands of pods. The k3s here had no metrics server, so
the autoscaler's failure is real and a working one was not seen.
