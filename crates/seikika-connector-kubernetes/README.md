# seikika-connector-kubernetes

[Find why a component's workload keeps restarting](https://seikika.com/connectors/kubernetes/).

A tool in the box that reads the workloads of one Kubernetes cluster and the pods behind them. It only reads. The portal passes `cluster`, `url`, `token`, `tokenFile` or `signIn` (EKS, GKE and AKS, with the identity the portal runs as), and optional `ca` or `caFile`, `namespaces` and `workloadUrl` in `SEIKIKA_CONNECTOR_CONFIG`.

- `kubernetes-workload` reports one deployment, stateful set, daemon set, cron job, or a job, replica set or pod that no other workload owns. It holds a status, the problems in words, replica counts, images, pods, services, ingresses and the autoscaler.
- The connector never asks for Secrets or ConfigMaps. It leaves environment values, commands, annotations and container output out of its records.
- It answers two live reads about one workload, which the portal never stores: `activity` (containers, CPU and memory use, events) and `logs` (the end of one container's log). Logs need a role of their own and a portal that allows them.
- A manifest's `workloads` rule shows the records on the page of the entity they run. The `backstage` package sets that rule from Backstage's Kubernetes annotations.

Run `scripts/kubernetes-acceptance.sh` for the conformance kit and a served portal, against the test suite's stand-in API server or, with `KUBERNETES_URL`, `KUBERNETES_CA` and `KUBERNETES_TOKEN`, a real cluster. [Example portal](../../examples/kubernetes/README.md)

[Operator guide](https://seikika.com/connectors/kubernetes/) · [Design](../../docs/design/kubernetes-workloads.md)
