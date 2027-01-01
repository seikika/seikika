---
title: Kubernetes connector configuration
description: Settings, cluster access, record fields and likely failures for the Kubernetes connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

Declare one connector entry per cluster. [Connector overview](/connectors/kubernetes/) · [Worked example](/connectors/kubernetes/example/) · [Set it up step by step](/operators/kubernetes/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `cluster` | Required | A name for the cluster. It appears on each workload and in its ID. `backstage.io/kubernetes-cluster` matches this name. |
| `url` | Required | HTTPS address of the API server, without credentials. HTTP is accepted for this machine only, as `kubectl proxy` serves it. |
| `token` | Omitted | Secret-backed service-account token. |
| `tokenFile` | Omitted | Path of a file that holds the token. The connector reads the file again for each command, so a replaced token takes effect. |
| `signIn` | Omitted | Sign in to a managed cluster with the portal’s own cloud identity: `eks`, `gke` or `aks`. [Settings for each](#sign-in-to-a-managed-cluster) |
| `ca` | The system's authorities | The cluster's certificate authority, as PEM or as the base64 text in a kubeconfig. When it is set, the connector trusts no other authority. |
| `caFile` | Omitted | Path of a file that holds the authority. Set `ca` or `caFile`, not both. |
| `namespaces` | All namespaces | List of namespaces to read. The connector then asks for namespaced lists only, so a role in each namespace is enough. |
| `workloadUrl` | Omitted | Address of a workload’s page in another tool. `{namespace}`, `{kind}` and `{name}` are replaced, and the workload’s name links to it. |

Set only one of `token`, `tokenFile` and `signIn`. Certificate checks cannot be turned off.

## Sign in to a managed cluster

`signIn` holds one of these objects. The connector gets a new token for each read and keeps none. [Prepare the identity](/operators/kubernetes/#sign-in-to-a-managed-cluster)

| Object | Setting | How to use it |
| --- | --- | --- |
| `eks` | `clusterName`, `region` | Required. Name and region of the cluster to read. |
| `eks` | `roleArn`, `tokenFile` | The IAM role, and the file with the pod’s web identity token. Set both, for IAM roles for service accounts. |
| `eks` | `credentialsUrl`, `credentialsTokenFile` | Where the container gets AWS credentials, and the file with the token it shows there. For Pod Identity, or for a portal on ECS, where the path in `AWS_CONTAINER_CREDENTIALS_RELATIVE_URI` works too and needs no token file. |
| `eks` | `stsUrl` | Address of AWS STS for the role exchange, if you use a private endpoint. The default is the region’s. |
| `gke` | `metadataUrl` | Address of the metadata server. The default is Google’s, so `gke: {}` is enough. |
| `aks` | `tenantId`, `clientId`, `tokenFile` | Required. The Entra tenant, the managed identity or application, and the file with the pod’s federated token. |
| `aks` | `authorityUrl` | Address of Microsoft Entra ID, such as `${env:AZURE_AUTHORITY_HOST}` in a sovereign cloud. The default is `https://login.microsoftonline.com`. |

The portal does not pass its environment to connectors, so name each variable with `${env:…}`. A variable that is not set counts as a missing setting.

## Declare the connector

```yaml
connectors:
  - name: production
    package: builtin:kubernetes
    runtime: in-image
    config:
      cluster: production
      url: https://k8s.example.com:6443
      token: ${secret:kubernetes-token}
      ca: ${env:KUBERNETES_CA}
    records: [kubernetes-workload]
    refresh: {kubernetes-workload: [external_ids]}
    freshness: {kubernetes-workload: 1m}
```

`freshness` sets how often the cluster is read in full. The Refresh button on a component’s page reads its workloads at once.

## Cluster access

To read workloads, the connector sends `GET` requests for ten lists. When someone opens a workload, it also reads that namespace’s events and pod metrics. Logs need a role of their own. [The role as a manifest](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/read-only.yaml)

| API group | Resources | If the role leaves them out |
| --- | --- | --- |
| Core | `pods` | The read fails and changes nothing |
| `apps` | `deployments`, `replicasets`, `statefulsets`, `daemonsets` | The read fails and changes nothing |
| `batch` | `jobs`, `cronjobs` | The read fails and changes nothing |
| Core, `networking.k8s.io`, `autoscaling` | `services`, `ingresses`, `horizontalpodautoscalers` | Workloads are shown without them, and the page lists what is missing |
| Core, `metrics.k8s.io` | `events`, `pods` | The page says that the token may not read them |
| Core | `get` on `pods/log`, `pods`, `replicasets` and `jobs` | The page says that the token may not read logs. [The log role](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/logs.yaml) |

It never requests Secrets or ConfigMaps. It requests a log only when a person or agent whom the portal allows asks for it, and only for a pod that the workload controls. The API returns whole pods, which contain environment values, commands, annotations and sometimes a crashed container’s last output. The connector drops all of these before it reports a record.

## Record kind

`kubernetes-workload` has the external ID `kubernetes:<cluster>/<namespace>/<kind>/<name>`, with the kind in lower case. There is one record for each deployment, stateful set, daemon set and cron job, and for each job, replica set or pod that none of these controls.

| Fields | Content |
| --- | --- |
| `cluster`, `namespace`, `kind`, `name`, `controller`, `labels`, `podLabels`, `createdAt`, `url` | What it is. `controller` is set for a replica set or pod of a custom controller, such as `Rollout/checkout`. |
| `status` | `healthy`, `progressing`, `degraded`, `failed`, `stopped` or `completed`. |
| `problems` | List of `reason`, `object`, `container`, `message`, `detail` and `severity` (`failure` or `warning`). |
| `replicas`, `autoscaler`, `schedule` | Counts of desired, ready, updated and available replicas, the autoscaler’s range, and a cron job’s schedule with its last three finished runs. |
| `pods`, `podCount` | Up to 100 pods with phase, ready containers, restarts and start time. Pods that are not ready come first. |
| `images`, `services`, `ingresses` | Container images, the services that select its pods, and the addresses that reach those services. |
| `unread` | Resources the token may not list. |

## Live reads

The connector answers two questions about one workload. Each starts a short-lived process of the connector, at most eight at once, and the portal stores nothing of the answer. The connector needs `runtime: in-image`.

| Address | Answer |
| --- | --- |
| `GET /v1/entities/{id}/workloads/activity?workload=` | `pods` with each container’s state, restarts, `cpuMillicores` and `memoryBytes` (each `used`, `request` and `limit`), `events` with the newest first, and `missing`, which says why a part was not read |
| `GET /v1/entities/{id}/workloads/logs?workload=&pod=` | `text` of the newest lines. Optional: `container`, `previous=true` for the run before the last restart, and `lines` up to 2,000 |

`workload` is the workload’s `id` in `GET /v1/entities/{id}/workloads`. An event has `withheld: true` if part of its message was left out because it can quote a container.

| Status | Meaning |
| --- | --- |
| 403 `logs-off` | The kind’s `workloads` rule does not allow logs. |
| 403 `forbidden` | The rule allows them, to other people. |
| 404 | The caller cannot view the entity, the entity does not show that workload, or the pod is gone. |
| 409 `not-live` | The connector is not running in this portal’s image, or does not answer live reads. |
| 502 `cluster-unreadable` | The cluster refused or did not answer. The portal’s log has the reason. |
| 503 `busy` | Too many live reads at once. Try again after a few seconds. |

## Fix a failed read

A failed read keeps the last known workloads. The connector’s error is on the portal’s Operations page.

| Message | What to do |
| --- | --- |
| `could not connect` | Check that the portal can reach `url`. If the cluster signs its own certificate, set `ca` or `caFile`. |
| `HTTP 401` | The token is wrong or has expired. `kubectl create token` makes a token that lasts one hour by default. |
| `sign-in:` | The cloud refused the portal’s identity, or could not be reached. The message names the service and gives its reason. For EKS, check the role’s trust policy. For AKS, check the federated credential’s subject. |
| `HTTP 401` with `signIn` | The cloud gave a token that the cluster does not accept. For EKS, check `clusterName`, `region` and the access entry. For AKS, check that the cluster uses Entra ID. |
| `HTTP 403` with `cannot list resource` | The role leaves out the named resource, or its binding covers one namespace. Add the resource, or set `namespaces`. |
| `check that url is the API server` | A login page or proxy answered. Use the API server’s own address. |

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-kubernetes/src) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/kubernetes) · [Portal manifest](/operators/manifest/)
