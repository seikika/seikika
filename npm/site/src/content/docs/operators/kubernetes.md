---
title: Show Kubernetes workloads
description: Show what each component runs in Kubernetes on its page, using the annotations your Backstage catalog already has.
availability:
  requires: [connector:kubernetes]
---

A component’s page can list what the component runs in your clusters: each workload with its state, replicas and pods, and what is wrong with it. If your catalog files have the annotations of Backstage’s Kubernetes plugin, you do not need to change them.

![The Workloads section of a component page: one of three workloads needs attention, a deployment whose container keeps exiting with code 3](/operators/kubernetes-workloads.png)

You need a portal, and permission to create a service account and a cluster role in each cluster.

## Give the portal read access to a cluster

1. Download the [read-only role](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/read-only.yaml) and review it. It creates the `seikika` namespace, the `seikika-reader` service account, and a role that can only read ten kinds of resource. Secrets, ConfigMaps and logs are not among them.
2. Apply it with `kubectl apply -f read-only.yaml`.
3. Check what the account can do. The first command should print `yes` and the second `no`.

```sh
account=system:serviceaccount:seikika:seikika-reader
kubectl auth can-i list pods --all-namespaces --as=$account
kubectl auth can-i list secrets --all-namespaces --as=$account
```

Choose how the connector signs in:

| The portal runs | Setting |
|---|---|
| In the cluster it reads | Run the pod as `seikika-reader`. Set `url` to `https://kubernetes.default.svc`, `tokenFile` to `/var/run/secrets/kubernetes.io/serviceaccount/token` and `caFile` to `ca.crt` in the same directory. Kubernetes replaces the token for you. |
| Anywhere else | Keep a [long-lived service-account token](https://kubernetes.io/docs/reference/access-authn-authz/service-accounts-admin/#manual-secret-management-for-serviceaccounts) in your secret store, or a file that you renew, and set `token` or `tokenFile`. |

The connector has no built-in sign-in for AWS, Google Cloud or Azure. Use a service-account token for their clusters too.

## Add the connector

Add one entry for each cluster. A cluster that is down then goes out of date on its own.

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

To read some namespaces only, list them under `namespaces` and bind the role in each. [All settings](/connectors/kubernetes/reference/)

## Say which workloads belong to a component

These annotations in `catalog-info.yaml` select workloads, as they do in Backstage:

| Annotation | Selects |
|---|---|
| `backstage.io/kubernetes-id: payments` | Workloads with the label `backstage.io/kubernetes-id: payments` |
| `backstage.io/kubernetes-label-selector: app=payments,tier!=test` | Workloads that match the selector. It takes the place of the ID |
| `backstage.io/kubernetes-namespace: payments` | Only that namespace |
| `backstage.io/kubernetes-cluster: production` | Only the cluster with that name in the connector’s `cluster` setting |

A component needs the first or the second. The label can be on the workload or on its pod template.

**If your components come from Backstage**, include the [Backstage package](/packages/backstage/) and stop here. It reads the annotations.

**If you map components yourself**, add a field and a `workloads` rule to the kind. The rule’s `select` gives a selector, or `null` for a component that runs nowhere.

```yaml
kinds:
  - name: Component
    # identityFrom, sources and map as before
    fields:
      kubernetesId: {type: string}
    workloads:
      from: '*/kubernetes-workload'
      select: >-
        has(entity.kubernetesId) ?
        {'selector': 'backstage.io/kubernetes-id=' + entity.kubernetesId} : null
```

The map can also contain `namespace` and `cluster`. The [example portal](https://github.com/seikika/seikika/tree/main/examples/kubernetes) reads both kinds of annotation from files.

## Decide who can see them

A person who can view a component sees its workloads. For everyone else, the component and its workloads are absent, and a direct address returns HTTP 404. [Authentication and authorization](/operators/access/)

To show workloads to a component’s owners only, set `facet: owner` in the rule, or `workloadsFacet: owner` under `with` for the Backstage package. Other people see a note that the workloads are withheld.

Before you connect a cluster, consider two things:

- Someone who can edit a component’s catalog file can point its annotations at any workload the connector reads. Limit `namespaces` if some workloads must stay private, or keep each component’s namespace in the portal, as below.
- If you also map `kubernetes-workload` records to a kind of their own, to score them, that kind has its own permission. Without one in your authorization model, every signed-in person sees every workload.

To fix the namespace, list it by component ID under `policies`, which only people who can change the portal can edit. A component that is not listed shows no workloads.

```yaml
policies:
  kubernetesNamespaces:
    component:payments: payments
kinds:
  - name: Component
    # fields and map as before
    workloads:
      from: '*/kubernetes-workload'
      select: >-
        has(entity.kubernetesId) && entity.id in policy.kubernetesNamespaces ?
        {'selector': 'backstage.io/kubernetes-id=' + entity.kubernetesId,
         'namespace': policy.kubernetesNamespaces[entity.id]} : null
```

This works only if a component ID belongs to one team. A catalog file that can claim the same ID gets that namespace.

## Verify the result

1. Run `seikika validate`, start the portal, and open a component that has an annotation.
2. Find **Workloads**. It gives the number of workloads, the labels that selected them, and when each cluster was read. A workload that needs attention comes first.
3. Open a workload’s pods and compare them with `kubectl get pods`.
4. Sign in as someone who cannot view the component, and open its address. The portal should answer that it does not exist.

Agents read the same answer from the `workloads` tool of the portal’s [MCP server](/users/api/), with the same permissions.

| What you see | What to do |
|---|---|
| No Workloads section | The component has neither annotation, or its kind has no `workloads` rule. |
| “Nothing in these clusters carries the labels” | Compare the selector on the page with `kubectl get deployments --show-labels`. |
| “Not read by its connector yet”, or “older than it should be” | Open **Operations** and read the connector’s error. [Fix a failed read](/connectors/kubernetes/reference/#fix-a-failed-read) |
| “This portal reads no cluster named …” | Make the annotation match the connector’s `cluster` setting. |

## Know the limits

- The portal shows no logs, events, metrics or shell. Set `workloadUrl` to link each workload to a tool that does.
- Data is as recent as the last read. The connector reads on its freshness interval and when someone selects **Refresh**.
- Custom resources are not read. The pods of an Argo Rollout show under its name.
- `seikika report` pages do not contain the section, because they are files without a portal’s permissions.

[How the connector and the rule work](https://github.com/seikika/seikika/blob/main/docs/design/kubernetes-workloads.md)
