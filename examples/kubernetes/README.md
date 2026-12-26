# Components and what they run in Kubernetes

Three components with Backstage descriptors, and one cluster read by
[`seikika-connector-kubernetes`](../../crates/seikika-connector-kubernetes/README.md). A component's
page shows its workloads. [Design](../../docs/design/kubernetes-workloads.md)

| File | Holds |
| --- | --- |
| [`seikika.yaml`](seikika.yaml) | The connectors, the `workloads` rule on Component, and an optional `Workload` kind with a `runtime` scorecard |
| [`catalog/`](catalog/) | One `catalog-info.yaml` per component: by id, by label selector, and without an annotation |
| [`cluster/read-only.yaml`](cluster/read-only.yaml) | The service account the connector signs in as, the ten resources it may list, and the events and metrics it reads when someone opens a workload |
| [`cluster/logs.yaml`](cluster/logs.yaml) | Optional: lets the same account read pod logs |
| [`cluster/workloads.yaml`](cluster/workloads.yaml) | Workloads to try it with: healthy, crashing, and missing a Secret |
| [`fixtures/`](fixtures/) | What the connector read from those workloads in k3s v1.34.1 |

```sh
seikika report examples/kubernetes --fixtures   # the runtime scorecard, without a cluster
scripts/kubernetes-acceptance.sh                # a served portal over a stand-in API server
```

The report carries the scorecard. The workloads on a component's page need a served portal.

## Use a cluster

You need a cluster you may create a namespace and a cluster role in, such as one from kind or k3s.

```sh
kubectl apply -f examples/kubernetes/cluster/
export KUBERNETES_URL=$(kubectl config view --minify -o jsonpath='{.clusters[0].cluster.server}')
export KUBERNETES_CA=$(kubectl config view --minify --raw \
  -o jsonpath='{.clusters[0].cluster.certificate-authority-data}')
export SEIKIKA_SECRET_KUBERNETES_TOKEN=$(kubectl -n seikika create token seikika-reader)
cd examples/kubernetes && seikika serve .
```

Open <http://127.0.0.1:8080/#entity/component%3Apayments>. The page lists `payments-worker` first,
with the exit code of its crash loop. Open its events to read its log too. To clean up, run
`kubectl delete -f examples/kubernetes/cluster/`.
