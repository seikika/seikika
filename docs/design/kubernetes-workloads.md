# Kubernetes workloads

*Status: built, 2026-12-25 ([D01MAP48TAJWBHMQ4JQ8W2V42N0](../decisions/D01MAP48TAJWBHMQ4JQ8W2V42N0.md)). About a tool, the `kubernetes` connector,
and the box, the `kinds[].workloads` rule and its page. Top-down work, on the central portal.*

## 1. Conclusion

A component's page shows what it runs in Kubernetes: each workload with its state, replicas and pods,
what is wrong with it in words, and when its cluster was last read. A Backstage catalog needs no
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

## 3. What stays in the cluster

| Never read | Read by the lists, dropped in the connector |
|---|---|
| Secrets, ConfigMaps, logs, events, nodes | Environment values, commands and arguments, volumes, annotations, `managedFields` |

A record is built field by field, so a new Kubernetes field is dropped until someone names it.

Kubernetes messages need more care. With `terminationMessagePolicy: FallbackToLogsOnError`, a crashed
container's last log lines are in its pod's status, and a failed start can quote its command. The
connector passes on a message only for conditions that controllers write and for four waiting reasons
that name an image, a Secret or a key, never a value. It explains every other reason itself.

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

**Whoever writes the annotation chooses what the page shows.** Someone who can edit a component's
catalog file can select any workload the connector reads, as in Backstage. The connector's
`namespaces` setting is the limit an operator controls.

## 6. Limits

- No logs, exec, pod metrics, events or custom resources. The replica set of a custom controller, such
  as an Argo Rollout, shows under that controller's name.
- Services that select no workload are not shown.
- The connector signs in with a bearer token or a token file. It has no built-in sign-in for a cloud
  provider.
- State is as fresh as the last read. The page gives that time, and says when a read is overdue.
- An answer holds 200 workloads, and a workload 100 pods, those that need attention first. Both give
  the total.
- `seikika report` and federated children do not carry the view.

## 7. Checks

| Claim | Check |
|---|---|
| Records, paging, expired lists, refusals, replaced tokens | `crates/seikika-connector-kubernetes/tests/connector.rs`, over objects recorded from k3s v1.34.1 |
| Values given to or printed by a container stay in the cluster | The same tests and `scripts/kubernetes-acceptance.sh`, which plant `canary-` values |
| Permission, facets, hidden entities | `crates/seikika-api/tests/authz.rs`, against OpenFGA |
| Selection, order, problems, MCP | `crates/seikika-api/tests/workloads.rs` |
| Backstage annotations | `packages/backstage/tests`, and the acceptance script through the `backstage` connector |
| The token's rights | The acceptance script against a real cluster |

## Sources

- Backstage v1.57.0: `plugins/kubernetes-common`, `plugins/kubernetes-backend` and
  [Configuring Kubernetes integration](https://backstage.io/docs/features/kubernetes/configuration)
- Kubernetes: [labels and selectors](https://kubernetes.io/docs/concepts/overview/working-with-objects/labels/),
  [API concepts](https://kubernetes.io/docs/reference/using-api/api-concepts/) (paging, HTTP 410),
  [termination messages](https://kubernetes.io/docs/tasks/debug/debug-application/determine-reason-pod-failure/)
