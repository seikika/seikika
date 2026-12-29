---
id: D01MAP93VM49DAFWRTGPMQ6WZZJ
decided: 2026-12-25T09:39:34Z
---

# The Kubernetes connector signs in to EKS, GKE and AKS with the portal's own identity

## Context and Problem Statement

This is about a tool, the `kubernetes` connector, and the `backstage` package. It was made in a coding
session and awaits the owner's review in the pull request.
[Design](../design/kubernetes-workloads.md#signing-in)

**Problem.** Most teams that use Backstage run managed clusters.
[D01MAP48TAJWBHMQ4JQ8W2V42N0](D01MAP48TAJWBHMQ4JQ8W2V42N0.md) left them with a long-lived
service-account token in a secret store, which has to be rotated by hand. Its rule also lets whoever
edits a catalog file choose the namespace a component shows.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where does the identity come from? | The place the portal runs: IAM roles for service accounts, EKS Pod Identity or ECS; Google's metadata server; Entra workload identity |
| What is stored? | Nothing. The connector gets a new token for each command, and none lives longer than the cloud's own hour or so |
| How does the connector learn of it? | From `signIn` in its config, with `${env:…}` for each variable. Connectors still inherit no credentials |
| What may the identity read? | What the cluster's role binding says. The guide binds the same list-only role, with no cloud access policy |
| Who fixes a component's namespace? | The operator may, with the `backstage` package's `workloadsNamespaces`. The default stays with the annotations, so existing catalogs still work |

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| The clouds' SDKs | Three large dependency trees for one or two requests each |
| An `exec` credential plugin, as `kubectl` uses | Each image would need the cloud's command line tools, and the connector would run programs named in config |
| Pass the clouds' variables to every connector | Every connector could then act as the portal's cloud identity |
| Cache tokens | Saves one request a minute, and adds expiry and storage to get right |

## Consequences

**Limits.** Tested against stand-ins written from the clouds' documentation, not on a real managed
cluster. No stored cloud keys, EC2 instance profiles, Azure managed identity endpoints, chained roles, or
Google federation from outside Google Cloud.

## Confirmation

**Evidence.** `cargo test -p seikika-connector-kubernetes` and `mise run acceptance:kubernetes`. The
[trial record](../research-log/2026-12-25-sign-in-to-managed-kubernetes-clusters-against-stand-ins.md)
says what each stand-in checks.

**Owner and reopening.** The connector maintainers. Reopen it when a real managed cluster refuses one of
these tokens, or when an operator needs an identity in the list of limits.
