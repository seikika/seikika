# Kubernetes workloads

*Status: built, 2026-12-25 ([D01MAP48TAJWBHMQ4JQ8W2V42N0](../decisions/D01MAP48TAJWBHMQ4JQ8W2V42N0.md); cloud sign-in,
[D01MAP93VM49DAFWRTGPMQ6WZZJ](../decisions/D01MAP93VM49DAFWRTGPMQ6WZZJ.md); events, metrics and logs,
[D01MAQJ18FJ068B95VXAW1ER76V](../decisions/D01MAQJ18FJ068B95VXAW1ER76V.md)). About a tool, the `kubernetes` connector,
and the box, the `kinds[].workloads` rule and its page. Top-down work, on the central portal.*

## 1. Conclusion

A component's page shows what it runs in Kubernetes: each workload with its state, replicas and pods,
what is wrong with it in words, and when its cluster was last read. Its events, CPU, memory and logs are
read when someone opens them, and never stored. A Backstage catalog needs no
change, because the `backstage` package reads the annotations of Backstage's Kubernetes plugin.

```text
cluster ──lists──▶ kubernetes connector ──records──▶ store ──▶ snapshot
                                                               │ kinds[].workloads.select
component's page ◀──permission of the component── matched by label selector
```

## 2. The connector

One entry reads one cluster, so a cluster that is down goes stale on its own. Each resync lists pods,
replica sets, jobs, deployments, stateful sets, daemon sets and cron jobs, then services, ingresses
and autoscalers. A record is one workload that no other built-in controller owns:
`kubernetes:<cluster>/<namespace>/<kind>/<name>`.

- **Children are listed before their controllers.** A pod listed first finds its replica set unless
  it was deleted in between. The other order would miss a new one.
- **A failed list closes nothing.** Records are removed only after every required list was read in
  full. Services, ingresses and autoscalers may be refused: the record then names them in `unread`,
  so a reader can tell none from not allowed.
- **A refresh reads the namespaces of its ids** with the same code, so a refreshed record equals a
  resynced one.
- **No existing tool covers it.** `kubectl` and kube-state-metrics return whole objects or metrics.
  Neither gives one record per workload, and `kubectl` output holds the values §3 keeps out.

`status` is one of `healthy`, `progressing`, `degraded`, `failed`, `stopped` and `completed`. A
rollout that waits is `progressing` until something is known to be wrong. A cron job is as good as
its last finished run.

### Signing in

A connector shows a bearer token: `token`, `tokenFile`, or one that `signIn` gets for each command.

| `signIn` | Exchange | Token's life |
|---|---|---|
| `eks` | The pod's web identity token for role credentials at STS, or container credentials (Pod Identity, ECS). Then a signed `GetCallerIdentity` address, as `aws eks get-token` makes | 15 minutes |
| `gke` | The metadata server's access token for the service account the portal runs as, with the two scopes that `gke-gcloud-auth-plugin` asks for | An hour at most |
| `aks` | The pod's federated token for an Entra token whose audience is the AKS server application | About an hour |

- **Nothing is ambient.** The portal clears a connector's environment, so each variable is named in the
  connector's config. Another connector is not told where the credentials are.
- **Nothing is kept.** One exchange per command costs a request a minute and leaves no cache to protect.
- **A credential goes to https only,** or to this machine and the clouds' own link-local addresses, which
  bypass a proxy. Redirects are not followed. A refusal that repeats the credential loses its text.
- **No cloud SDK.** The exchanges are one or two requests each. The EKS signature is checked against
  vectors from botocore, AWS's own signer.

### Live reads

`activity` and `logs` are [live reads](./connector-control.md#10-live-reads) about one workload.

| Read | Requests | Answer |
|---|---|---|
| `activity` | The namespace's ten lists, its events, and its pods in `metrics.k8s.io` | Containers with state, restarts, and CPU and memory used, requested and limited; events of the workload, what it controls and its autoscaler |
| `logs` | The pod, its controllers up to the workload, then its log | The newest lines of one container, 200 unless asked, at most 2,000 and 256 KiB |

- **A pod is checked by its controllers, as the cluster names them now.** A request that names another
  workload's pod gets the answer for a pod that does not exist, and no log is requested.
- **The end of a log is kept in the connector.** Kubernetes' `limitBytes` keeps the oldest of the lines
  asked for, which are the wrong ones.
- **Terminal commands are removed,** so a log cannot recolor or rewrite the terminal of whoever prints it.
- **Events and metrics may be missing.** The answer says for each whether the token may not read it or
  the cluster does not serve it.

## 3. What stays in the cluster

| Never read | Read by the lists, dropped in the connector |
|---|---|
| Secrets, ConfigMaps, nodes | Environment values, commands and arguments, volumes, annotations, `managedFields` |

A record is built field by field, so a new Kubernetes field is dropped until someone names it.

Kubernetes messages need more care. With `terminationMessagePolicy: FallbackToLogsOnError`, a crashed
container's last log lines are in its pod's status, and a failed start can quote its command. The
connector passes on a message only for conditions that controllers write and for four waiting reasons
that name an image, a Secret or a key, never a value. It explains every other reason itself.

Events have the same problem. A failed probe's event holds what the probe printed. For a reader who may
not read logs, the connector passes on messages for a list of reasons that Kubernetes writes from names
and counts, cuts a probe's output off, and marks the event `withheld`. A reader who may read logs gets
every message, since the log tells more.

A log is not filtered. It can hold secrets, and a pattern that finds some of them would invite trust it
does not earn. So logs are off by default, and turning them on takes a second role in the cluster and the
rule's `logs`.

One path stays open: a cluster's own admission policy can refuse a pod with any text, which Kubernetes
puts in a condition. If your policies quote values, their messages show on the page.

## 4. The `workloads` rule

```yaml
kinds:
  - name: Component
    workloads:
      from: '*/kubernetes-workload'
      select: 'has(entity.kubernetes) ? entity.kubernetes : null'
      facet: owner        # optional
      logs: operator      # optional; nobody without it
```

`select` is CEL over `entity` and `policy`. It gives `null` for an entity that runs nowhere, or a map
with a `selector` and optionally a `namespace` and `cluster`. The selector has the syntax of
`kubectl --selector`. It is matched against a workload's labels, then against the labels of the pods
it makes. An empty selector is refused, because Kubernetes reads it as everything.

No derive stage reads these records. A workload is neither an entity nor an input to a rule, so a pod
restart changes no score. An operator who wants scorecards over workloads maps the same records to a
kind, as [examples/kubernetes](../../examples/kubernetes/README.md) does.

| Backstage annotation | Effect |
|---|---|
| `backstage.io/kubernetes-id` | Selects `backstage.io/kubernetes-id=<value>` |
| `backstage.io/kubernetes-label-selector` | Used as written, and wins over the id |
| `backstage.io/kubernetes-namespace` | Limits the namespace |
| `backstage.io/kubernetes-cluster` | Limits the cluster, by the name in the connector's `cluster` setting |

Two differences from Backstage 1.57. The match on pod labels finds a workload whose own labels are
missing. The cluster annotation always applies, while Backstage reads it only with its
`singleTenant` locator.

## 5. Permissions

`GET /v1/entities/{id}/workloads` answers as the entity itself does: 401 without a session, and the
same 404 for an entity the caller may not view and for one that does not exist. A facet on the rule,
or on any field `select` reads, withholds the workloads with a marker that names who can see them. The
count and the selector are withheld too. Answers are `private, no-store`. The MCP tool `workloads`
and an entity's refresh use the same check.

A live read is allowed exactly when that answer shows the caller the workload. It is checked in the
request, against one published snapshot, before the cluster is asked. `logs` names the facet of the logs:
`none` (the default), `operator`, `public`, or any other name for the owners. The page's `logs` is
`true`, a marker for who may read them, or `null`. The server's log records who read which log.

Backstage 1.57 reads logs and events through its proxy endpoint, under the one permission
`kubernetes.proxy`, which "allows the user to make arbitrary requests" to the API server. Here a request
names a workload the entity shows, and nothing else in the cluster can be asked for.

**Whoever writes the annotation chooses what the page shows.** Someone who can edit a component's
catalog file can select any workload the connector reads, as in Backstage. The connector's
`namespaces` setting is one limit an operator controls. The other is a `select` that takes the namespace
from `policies`, which the `backstage` package offers as `workloadsNamespaces`.

## 6. Limits

- No shell, custom resources, history of CPU and memory, or log that follows. Live reads need the connector
  in the image. The replica set of a custom controller, such
  as an Argo Rollout, shows under that controller's name.
- Services that select no workload are not shown.
- Cloud sign-in was not tried on EKS, GKE or AKS. [Integration evidence](./integration-evidence.md) lists
  what was tested instead. It takes the identity of the
  place the portal runs: no stored keys, EC2 instance profiles, Azure managed identity endpoints, roles
  chained across accounts, or Google federation from outside Google Cloud.
- State is as fresh as the last read. The page gives that time, and says when a read is overdue.
- An answer holds 200 workloads, and a workload 100 pods, those that need attention first. Both give
  the total.
- `seikika report` and federated children do not carry the view.

## 7. Checks

| Claim | Check |
|---|---|
| Records, paging, expired lists, refusals, replaced tokens | `crates/seikika-connector-kubernetes/tests/connector.rs`, over objects recorded from k3s v1.34.1 |
| Values given to or printed by a container stay in the cluster | The same tests and `scripts/kubernetes-acceptance.sh`, which plant `canary-` values |
| Permission, facets, hidden entities | `crates/seikika-serve/tests/authz.rs`, against OpenFGA |
| Selection, order, problems, MCP | `crates/seikika-serve/tests/workloads.rs` |
| Events, use, logs, another workload's pod, a probe's output | `tests/connector.rs`, `src/live.rs` and `src/problems.rs` |
| Live reads: permission, the `logs` facet, failures | `crates/seikika-serve/tests/authz.rs` and `tests/workloads.rs` |
| Backstage annotations | `packages/backstage/tests`, and the acceptance script through the `backstage` connector |
| Cloud sign-in: requests, refusals, no credential told | `tests/connector.rs` against `tests/common/identity.rs`, and `src/signin.rs` for the EKS signature |
| A namespace fixed in the portal | The acceptance script, through the `backstage` package |
| The token's rights | The acceptance script against a real cluster |

## Sources

- AWS: [EKS identity and access](https://docs.aws.amazon.com/eks/latest/best-practices/identity-and-access-management.html),
  [Pod Identity](https://docs.aws.amazon.com/eks/latest/userguide/pod-id-how-it-works.html),
  [container credentials](https://docs.aws.amazon.com/sdkref/latest/guide/feature-container-credentials.html), and
  the source of `aws eks get-token` and aws-iam-authenticator
- Google: [authenticate to the API server](https://docs.cloud.google.com/kubernetes-engine/docs/how-to/api-server-authentication)
- Microsoft: [client credentials with a federated credential](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow),
  [kubelogin's AKS application](https://azure.github.io/kubelogin/concepts/aks.html)
- Backstage v1.57.0: `plugins/kubernetes-react` (`PodLogs`, `Events`, `ContainerCard`),
  `docs/features/kubernetes/permissions.md`, `plugins/kubernetes-common`, `plugins/kubernetes-backend` and
  [Configuring Kubernetes integration](https://backstage.io/docs/features/kubernetes/configuration)
- Kubernetes: [labels and selectors](https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/),
  [API concepts](https://kubernetes.io/docs/reference/using-api/api-concepts/) (paging, HTTP 410),
  [termination messages](https://kubernetes.io/docs/tasks/debug/debug-application/determine-reason-pod-failure/)
