---
title: Show Kubernetes workloads
description: Show what each component runs in Kubernetes on its page, using the annotations your Backstage catalog already has.
availability:
  requires: [connector:kubernetes]
---

A component’s page can list what the component runs in your clusters: each workload with its state, replicas and pods, and what is wrong with it. Someone who opens a workload also gets its events, its CPU and memory use and, if you allow it, its logs. If your catalog files have the annotations of Backstage’s Kubernetes plugin, you do not need to change them.

![The Workloads section of a component page: one of three workloads needs attention, a deployment whose container keeps exiting with code 3](/operators/kubernetes-workloads.png)

You need a portal, and permission to create a service account and a cluster role in each cluster.

## Give the portal read access to a cluster

1. Download the [read-only role](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/read-only.yaml) and review it. It creates the `seikika` namespace, the `seikika-reader` service account, and a role that can only read ten kinds of resource, events, and pod metrics. Secrets, ConfigMaps and logs are not among them.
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
| With an identity in AWS, Google Cloud or Azure, and the cluster is on EKS, GKE or AKS | Set `signIn`. The connector gets a new short-lived token for each read, so there is no key to store. [Sign in to a managed cluster](#sign-in-to-a-managed-cluster) |
| Anywhere else | Keep a [long-lived service-account token](https://kubernetes.io/docs/reference/access-authn-authz/service-accounts-admin/#manual-secret-management-for-serviceaccounts) in your secret store, or a file that you renew, and set `token` or `tokenFile`. |

### Sign in to a managed cluster

Each cloud gives the portal an identity through its own environment, so you do not create or store a key. The cluster still decides what that identity may read. Give it the `seikika-workload-reader` role from the file you applied, and no cloud role that grants more.

Bind the role to the identity, with the `kind` and `name` from the table:

```yaml
apiVersion: rbac.authorization.k8s.io/v1
kind: ClusterRoleBinding
metadata: {name: seikika-portal}
roleRef: {apiGroup: rbac.authorization.k8s.io, kind: ClusterRole, name: seikika-workload-reader}
subjects:
  - {apiGroup: rbac.authorization.k8s.io, kind: Group, name: seikika-readers}
```

| Cluster | Prepare the identity | `kind` and `name` in the binding |
|---|---|---|
| EKS | Give the portal’s pod an IAM role, with [IAM roles for service accounts](https://docs.aws.amazon.com/eks/latest/userguide/iam-roles-for-service-accounts.html) or [Pod Identity](https://docs.aws.amazon.com/eks/latest/userguide/pod-identities.html). The role needs no permission policy. Then create an [access entry](https://docs.aws.amazon.com/eks/latest/userguide/create-k8s-group-access-entry.html) for it with `--kubernetes-groups seikika-readers` and no access policy | `Group`, `seikika-readers` |
| GKE | Run the portal as an IAM service account. In a GKE pod, [link the pod’s service account to it](https://docs.cloud.google.com/kubernetes-engine/docs/how-to/workload-identity) | `User`, the IAM service account’s email |
| AKS | The cluster needs Microsoft Entra ID sign-in. Set up [workload identity](https://learn.microsoft.com/azure/aks/workload-identity-overview) for the portal’s pod, and put its managed identity in an Entra group | `Group`, the Entra group’s object ID |

Then replace `token` in the connector’s `config` with one of these:

```yaml
# EKS, with IAM roles for service accounts
signIn:
  eks:
    clusterName: production
    region: eu-west-1
    roleArn: ${env:AWS_ROLE_ARN}
    tokenFile: ${env:AWS_WEB_IDENTITY_TOKEN_FILE}
```

```yaml
# EKS, with Pod Identity
signIn:
  eks:
    clusterName: production
    region: eu-west-1
    credentialsUrl: ${env:AWS_CONTAINER_CREDENTIALS_FULL_URI}
    credentialsTokenFile: ${env:AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE}
```

```yaml
# GKE, from a GKE pod, Cloud Run or a Compute Engine machine
signIn:
  gke: {}
```

```yaml
# AKS
signIn:
  aks:
    tenantId: ${env:AZURE_TENANT_ID}
    clientId: ${env:AZURE_CLIENT_ID}
    tokenFile: ${env:AZURE_FEDERATED_TOKEN_FILE}
```

On GKE, a cluster address that ends in `gke.goog` is the DNS-based one. It also needs a custom IAM role with [`container.clusters.connect`](https://cloud.google.com/blog/products/containers-kubernetes/new-dns-based-endpoint-for-the-gke-control-plane/) for the account, and no `ca`. A Compute Engine machine needs the `userinfo.email` access scope.

The clouds set these variables in the portal’s pod. `clusterName` and `region` are those of the cluster to read, which can differ from the portal’s own. Keep `url` and `ca` as the cloud gives them for the cluster.

If a read fails with HTTP 403, the connector’s error quotes the user name that the cluster saw. Compare it with the binding.

:::caution
These sign-ins have not yet been tried on a real EKS, GKE or AKS cluster, so check the first read before you rely on it. The EKS and AKS sign-ins were tested on a Kubernetes API server on our own machine. It checked EKS tokens with AWS’s `aws-iam-authenticator` and AKS tokens with OpenID Connect. The GKE request was compared with the one that Google’s own library sends.
:::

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

**If your components come from Backstage**, include the [Backstage package](/packages/backstage/) and stop here. It reads the annotations of components and resources.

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

To show workloads to a component’s owners only, set `facet: owner` in the rule, or `workloadsFacet: owner` under `with` for the Backstage package. Other people see a note that the workloads are withheld. The same applies when `select` reads a field with a `facet`, or any field of a `kindExtensions` namespace that has one.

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

With the Backstage package, give it the list under `with` where you include the package, and write no rule:

```yaml
with:
  workloadsNamespaces:
    component:acme/payments: payments
```

This works only if a component ID belongs to one team. A catalog file that can claim the same ID gets that namespace.

## Show events, CPU and memory

You do not need to set anything. When someone opens **Events, CPU and memory** under a workload, the portal reads them from the cluster at that moment and stores nothing. Whoever can see the workload can see them.

- CPU and memory need a [metrics server](https://github.com/kubernetes-sigs/metrics-server) in the cluster. Without one, the page says so and shows the rest.
- A Kubernetes event can quote the output of a health check or the command that failed to start. The page leaves such text out for people who cannot read the workload’s logs.
- The connector must have `runtime: in-image`.

If you applied an earlier version of `read-only.yaml`, apply it again. The older role does not include events and metrics.

## Let people read logs

Logs are off until you allow them in two places, because a log can hold anything that a program prints, including passwords and customer data. The portal does not remove secrets from a log.

1. Let the connector read them. Review the [log role](https://github.com/seikika/seikika/blob/main/examples/kubernetes/cluster/logs.yaml) and run `kubectl apply -f logs.yaml`. For some namespaces only, bind the role in each with a `RoleBinding` instead. With `signIn`, bind it to the same user or group as the read-only role.
2. Say who can read them, with `logs` in the kind’s `workloads` rule:

```yaml
workloads:
  from: '*/kubernetes-workload'
  select: "{'selector': 'app=' + entity.title}"
  logs: owner
```

With the Backstage package, set `workloadsLogs: owner` under `with` instead.

| Value | Who can read the logs |
|---|---|
| `none`, or no setting | Nobody |
| `operator` | Portal admins |
| `owner` | The component’s owners and portal admins |
| `public` | Everyone who can see the workload |

A person must also be able to see the workload. Whoever edits a catalog file chooses what its annotations select, so with `owner` they can read the logs of any workload the connector reads. [Fix the namespace in the portal](#decide-who-can-see-them) before you allow logs in a cluster that teams share.

The page shows the newest 200 lines of one container, or up to 2,000 lines and 256 KiB. A container that has restarted can also show the log from before the restart. The portal stores no log text. Its own log records who read which pod’s log.

## Verify the result

1. Run `seikika validate`, start the portal, and open a component that has an annotation.
2. Find **Workloads**. It gives the number of workloads, the labels that selected them, and when each cluster was read. A workload that needs attention comes first.
3. Open a workload’s pods and compare them with `kubectl get pods`.
4. Open **Events, CPU and memory** and compare the numbers with `kubectl top pods --containers`.
5. If you allowed logs, sign in as someone who should not read them. The page should have no **Show** button and say who can read them.
6. Sign in as someone who cannot view the component, and open its address. The portal should answer that it does not exist.

Agents get the same answers from the `workloads`, `workload_activity` and `workload_logs` tools of the portal’s [MCP server](/users/api/), with the same permissions.

| What you see | What to do |
|---|---|
| No Workloads section | The component has neither annotation, or its kind has no `workloads` rule. |
| “Nothing in these clusters carries the labels” | Compare the selector on the page with `kubectl get deployments --show-labels`. |
| “Not read by its connector yet”, or “older than it should be” | Open **Operations** and read the connector’s error. [Fix a failed read](/connectors/kubernetes/reference/#fix-a-failed-read) |
| No **Events, CPU and memory** under a workload | The connector is not running, is an older version, or is not `runtime: in-image`. Open **Operations**. |
| “The connector’s token may not read them” | Apply `read-only.yaml` again. |
| “The connector’s token may not read pod logs in this namespace” | Apply `logs.yaml`, or bind its role in that namespace. |
| “This portal reads no cluster named …” | Make the annotation match the connector’s `cluster` setting. |

## Know the limits

- The portal shows the use at this moment, not a history. It does not follow a log as it grows, and offers no shell. Set `workloadUrl` to link each workload to a tool that does.
- Kubernetes keeps events for one hour by default, and logs only for the current and the previous run of a container.
- Data is as recent as the last read. The connector reads on its freshness interval and when someone selects **Refresh**.
- Custom resources are not read. The pods of an Argo Rollout show under its name.
- `seikika report` pages do not contain the section, because they are files without a portal’s permissions.

[How the connector and the rule work](https://github.com/seikika/seikika/blob/main/docs/design/kubernetes-workloads.md)
