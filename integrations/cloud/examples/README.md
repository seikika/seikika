# Try a company standard locally

Run from the checkout root after [building the tools](../README.md#replay-locally).
Use the matching CLI, runner and assessments connector. The first exercise uses
Python 3.11+ and a synthetic plan. It needs no provider credentials.

```sh
python3 -B integrations/cloud/examples/verify.py
```

The script feeds [a small nested module](plan.json) to the real gate three times.
It checks each exit code and exits successfully only when all decisions match.

| Change to the gateway | Expected gate result | Next step |
| --- | --- | --- |
| Create a LoadBalancer with no billing label | 1, fail | Ask the owner for its product budget |
| Set the label to checkout | 0, pass | Confirm that checkout owns the cost |
| Leave the labels unknown until apply | 2, unknown | Supply a known value and plan again |

To see one failure in isolation, run the command below. Expect a nonzero exit and
the address `module.checkout.kubernetes_service_v1.gateway`.

```sh
python3 -B integrations/cloud/gate.py terraform integrations/cloud/examples/plan.json
```

The [script](verify.py) changes the sample in memory. For a real change, edit
[the Terraform declaration](../README.md#allocate-a-load-balancer-before-merging)
and regenerate the plan. The plan reader reconciles the proposed values with
each change. Both the live and plan readers send the same three fields to
[chargeback.yaml](../chargeback.yaml). To adapt the example, replace the budgets
and repair text together, test an allowed and a rejected value and regenerate
[the agent guidance](../README.md#supply-the-standard-to-a-coding-agent).

## Try the same graph feature outside infrastructure

```sh
seikika validate packages/backstage/tests
seikika test packages/backstage/tests
```

The [Backstage catalog](../../../packages/backstage/fragments/catalog.yaml)
defines the following computed field on a component.

```yaml
apiSuppliers:
  facet: operator
  type: list
  items: string
  traverse: [consumesApi, ^providesApi]
  computed: paths.map(p, p[1].id)
```

Follow the consumed API, then walk backwards from that API to each provider.
The first element of a path is the API and the second is the provider. The
starting component is omitted. Two APIs can yield the same supplier twice.
The fixture resolves an alias across catalogs. A component with no matching
walk returns an empty list. Walks have one to six steps and may revisit a vertex.
Exceeding 16,384 cumulative edge visits for a walk leaves the field unset with
a diagnostic. Treat that as incomplete analysis.

## Choose the next exercise

- [Generate a four-provider portal and compare successive reports](../README.md#replay-locally).
- [Run the Kubernetes repair, Terraform branch and PostgreSQL restart exercises](../../../experiments/cartography/NOTES.md#reproduce).
- [Check recorded Cartography results offline or repeat the comparison](../../../experiments/cartography/NOTES.md#side-by-side-replay).
