---
"seikika": minor
---

The kubernetes connector can sign in to Amazon EKS, Google GKE and Azure AKS with the identity the portal runs as. Set `signIn` in its config. It gets a short-lived token for each read, so there is no key to store. In the Backstage package, set `workloadsNamespaces` to fix the one namespace each component may show workloads from.
