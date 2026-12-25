---
title: Kubernetes connector configuration
description: Settings, cluster access, record fields and likely failures for the Kubernetes connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. Declare one connector entry per cluster. [Connector overview](/connectors/kubernetes/) · [Worked example](/connectors/kubernetes/example/) · [Set it up step by step](/operators/kubernetes/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `cluster` | Required | A name for the cluster. It appears on each workload and in its ID. `backstage.io/kubernetes-cluster` matches this name. |
| `url` | Required | HTTPS address of the API server, without credentials. HTTP is accepted for this machine only, as `kubectl proxy` serves it. |
| `token` | Omitted | Secret-backed service-account token. |
| `tokenFile` | Omitted | Path of a file that holds the token. The connector reads the file again for each command, so a replaced token takes effect. Set `token` or `tokenFile`, not both. |
| `ca` | The system's authorities | The cluster's certificate authority, as PEM or as the base64 text in a kubeconfig. When it is set, the connector trusts no other authority. |
| `caFile` | Omitted | Path of a file that holds the authority. Set `ca` or `caFile`, not both. |
| `namespaces` | All namespaces | List of namespaces to read. The connector then asks for namespaced lists only, so a role in each namespace is enough. |
| `workloadUrl` | Omitted | Address of a workload’s page in another tool. `{namespace}`, `{kind}` and `{name}` are replaced, and the workload’s name links to it. |

Certificate checks cannot be turned off.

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

The connector sends `GET` requests for ten lists. Grant `list` on them and nothing else. [The role as a manifest](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/read-only.yaml)

| API group | Resources | If the role leaves them out |
| --- | --- | --- |
| Core | `pods` | The read fails and changes nothing |
| `apps` | `deployments`, `replicasets`, `statefulsets`, `daemonsets` | The read fails and changes nothing |
| `batch` | `jobs`, `cronjobs` | The read fails and changes nothing |
| Core, `networking.k8s.io`, `autoscaling` | `services`, `ingresses`, `horizontalpodautoscalers` | Workloads are shown without them, and the page lists what is missing |

It never requests Secrets, ConfigMaps, events or logs. The API returns whole pods, which contain environment values, commands, annotations and sometimes a crashed container’s last output. The connector drops all of these before it reports a record.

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

## Fix a failed read

A failed read keeps the last known workloads. The connector’s error is on the portal’s Operations page.

| Message | What to do |
| --- | --- |
| `could not connect` | Check that the portal can reach `url`. If the cluster signs its own certificate, set `ca` or `caFile`. |
| `HTTP 401` | The token is wrong or has expired. `kubectl create token` makes a token that lasts one hour by default. |
| `HTTP 403` with `cannot list resource` | The role leaves out the named resource, or its binding covers one namespace. Add the resource, or set `namespaces`. |
| `check that url is the API server` | A login page or proxy answered. Use the API server’s own address. |

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-kubernetes/src) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/kubernetes) · [Portal manifest](/operators/manifest/)
