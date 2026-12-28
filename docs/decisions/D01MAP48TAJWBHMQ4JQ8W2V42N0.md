---
id: D01MAP48TAJWBHMQ4JQ8W2V42N0
decided: 2026-12-25T08:14:54Z
---

# A Kubernetes connector, and workloads shown through the entity they run

## Context and Problem Statement

This is about both ends. The `kubernetes` connector is a tool. The manifest's `kinds[].workloads`
rule and its page are the box. It was made in a coding session and awaits the owner's review in the
pull request. [Design](../design/kubernetes-workloads.md)

**Problem.** Backstage's Kubernetes plugin shows what a component runs. Seikika had no connector or
view for it, which the comparison with Backstage records as a missing capability.
[D01M944WKK8VSJEPRFPPDH137R7](D01M944WKK8VSJEPRFPPDH137R7.md) put a Kubernetes connector after a
benchmark. The owner asked for the capability now, so this decision replaces that ordering for
Kubernetes only. The connector protocol does not change.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Who reads the cluster? | A first-party connector, one entry per cluster, on a freshness interval. The portal server never calls a cluster while it answers a request |
| With what access? | A service account that may list ten resources and nothing else. No Secrets, ConfigMaps, logs, events, exec or proxy |
| What leaves the cluster? | Named fields only. Environment values, commands, volumes, annotations and what a container printed are dropped in the connector, and messages that could quote them are replaced |
| How does an entity find its workloads? | `kinds[].workloads.select`, CEL that gives a label selector and optionally a namespace and cluster |
| Do existing Backstage catalogs work? | Yes. The `backstage` package turns the four `backstage.io/kubernetes-*` selection annotations into that rule |
| Who may see a workload? | Whoever may view the entity, less any facet on the rule or on a field that `select` reads. Workload records are not entities, so nothing else lists them |

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| Map each workload to an entity and relate it to its component | Works today and stays possible, for scorecards. As the only way, every workload would need its own authorization type to be as private as its component, and a pod restart would change the catalog |
| Call the API server when a page opens, as Backstage does | The server would hold cluster credentials and wait on a remote cluster. Backstage's proxy endpoint is a larger surface than a read of ten lists |
| The `runner` connector around `kubectl get -o json` | `kubectl` returns whole objects, with environment values and container messages, so the filter would be each operator's to write |
| The [cloud-kubernetes package](../../integrations/cloud/packages/cloud-kubernetes) | It reviews access rules. It does not read workloads |
| Watch streams | Fresher, with a connection per resource and per cluster. Reopen when a minute is too old for a real use |

## Consequences

**Limits.** No logs, exec, pod metrics or custom resources. The connector takes a bearer token or a
token file, so clusters on EKS, GKE or AKS need a service-account token. The view is in the served
portal only: `seikika report` and federated children do not carry it.

## Confirmation

**Evidence.** `mise run acceptance:kubernetes` passed against a real k3s v1.34.1 and against the
stand-in CI uses. The [trial record](../research-log/2026-12-25-read-a-kubernetes-clusters-workloads-into-a-portal.md)
lists what was checked and what was not.

**Owner and reopening.** The connector maintainers own the connector, and the portal maintainers own
the rule. Reopen it when an operator needs a cloud provider's sign-in, custom resources or fresher
data, or when a value from a container reaches a record.
