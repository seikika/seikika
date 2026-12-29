---
date: 2026-12-25
---

# Sign in to managed Kubernetes clusters against stand-ins

**Question.** Does the `kubernetes` connector get the token that EKS, GKE and AKS document, for each
read, without telling anyone the credentials on the way?

**Setup.** The connector binary over stdio, the stand-in API server that replays a real k3s v1.34.1, and
stand-ins for four identity services
([identity.rs](../../crates/seikika-connector-kubernetes/tests/common/identity.rs)). No cloud account was
used or created.

| Check | Against | Result |
|---|---|---|
| EKS token's signature, for `eu-west-1` and `cn-north-1` | Vectors made with botocore 1.45.8, AWS's own signer | Equal |
| EKS with a role and web identity token, then a list | A stand-in STS that checks every form field and answers in XML | Read every workload |
| EKS with Pod Identity, then a list | A stand-in that checks the `Authorization` header | Read every workload |
| GKE | A stand-in metadata server that requires `Metadata-Flavor: Google` | Read every workload |
| AKS | A stand-in Entra token endpoint that checks every form field | Read every workload |
| Each refusal, an unreachable service and a missing token file | The same | The command fails, says why, asks the cluster nothing and removes nothing |
| `canary` values in every credential | Every message the connector wrote | In none |
| A component that copies another's annotations, with `workloadsNamespaces` set | A served portal with the `backstage` package | Shows no workloads |

**What the stand-ins cannot show.** They accept what the documentation describes, as read on this date. A
real cloud can differ: STS and Entra trust policies, the audience a cluster accepts, the user name a
cluster maps an identity to, and Google's scopes were not exercised. The EKS signature is the
exception, since it was compared with AWS's own code.

**Not checked.** Any real EKS, GKE or AKS cluster, sovereign clouds, private STS endpoints, or a proxy
between the portal and the identity service.
