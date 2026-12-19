# Optional cloud inventory packages

These seven source packages can be adopted separately. The shared [inventory model](packages/cloud-inventory/README.md)
maps a provider scope and its resources into the catalog. Add any combination of
[AWS](packages/cloud-aws/README.md), [Azure](packages/cloud-azure/README.md),
[GCP](packages/cloud-gcp/README.md), [Kubernetes](packages/cloud-kubernetes/README.md),
[Cloudflare](packages/cloud-cloudflare/README.md) and
[software inventory](packages/cloud-software/README.md).
Each adapter runs under the standard runner. Neither Cartography nor Neo4j is a runtime
dependency. The comparison harness has its own [instructions and results](../../experiments/cartography/README.md).

See the [internal validation record](../../experiments/cartography/READINESS.md)
for measured coverage, known gaps and the decision on retiring Cartography.
For repeatable local collection, use the [transactional refresh command](OPERATIONS.md#publish-a-complete-refresh).
The standalone ledger below covers the original ownership and workload checks.
Use refresh.py to include Worker telemetry and software graph validation.

See [adapter and agent guidance](AUTHORING.md) to create a replay package.
Start with the [examples](examples/README.md) to try a company billing rule.
Use the [operations guide](OPERATIONS.md) to choose coverage, handle failures and
decide when an existing check can be retired.

## Replay locally

Use Python 3.11+ and build the CLI and matching runner and assessments connectors from
this checkout. Older published binaries lack the traversal field. From the repository
root with the [development tools](../../AGENTS.md#read-first) installed, build once.
The first example needs no cloud credentials, Terraform, database or Cartography.

```sh
pnpm install --frozen-lockfile
mise run build
export PATH="$PWD/target/debug:$PATH"
python3 -B integrations/cloud/examples/verify.py
```

For the inventory exercise, use a fresh shell in the same checkout with the
built tools on PATH. Install PyYAML for the fixture helpers.

```sh
umask 077
demo=$(mktemp -d)
python3 -B experiments/cartography/fixtures.py "$demo/portal"
cd "$demo/portal"
seikika validate .
seikika report . -o json --out report.json --html report.html
python3 cloud-inventory/ledger.py history.sqlite report.json
```

The first ledger run exits 1 because it records new findings. Repeat the last command
to check for an empty change set. In the report, look for four reconciled scopes, nine
resources, six pod decisions and one access review. Two other pods lack owners. The
fixture sets its minimum counts from known examples. Supply your own independent
expectations for any operational review. The snapshot expires after 15 minutes.

## Adopt one provider

Vendor the desired directories from a reviewed commit, retaining their relative paths.
This example assumes a checkout containing the packages at their original locations.

```yaml
apiVersion: seikika.com/v1alpha1
portal: {name: inventory, owner: group:platform, seikika: "0.1"}
include:
  - package: integrations/cloud/packages/cloud-inventory
  - package: integrations/cloud/packages/cloud-aws
    with: {plan: aws-plan.json, snapshot: aws.json}
```

Set the provider's `runtime` parameter to the trusted path to the shared
`cloud-inventory/collect.py` when moving the directories. Each provider's own script
is resolved from its package. Inspect all three paths before running, since the runner
executes local code. Only use trusted provider modules. Run live collection separately
in an authorized, read-only context with the provider's CLI. This example creates a
new snapshot file and refuses to overwrite an existing one.

```sh
umask 077
base=integrations/cloud/packages
python3 -B "$base/cloud-inventory/collect.py" --capture \
  "$base/cloud-aws/collect.py" aws-plan.json aws.json
seikika report . -o json --out report.json
```

Keep snapshots, reports and history private. For a refresh, capture under a fresh
filename and select it only after successful collection. Each collection records
its start time. Errors, wrong scopes, stale input and failed minimum checks stop
the run. A successful command cannot prove the caller saw everything. Review provider
permissions, expected accounts and minimums independently. A missing grant can still
look like a revocation when it was outside the protected set.

## Adoption and removal

The platform team owns the rules. Try them in report mode. Track inventory that lacks
an owner, unresolved scopes, collection failures and decisions that reviewers overturn.
After two refresh cycles, compare with the provider's own inventory and ask the teams
whether the findings led to action. To retire a source, archive its latest plan and ledger,
remove its include and commands, review the resulting scope change, then start a new
ledger. Remove the shared model with the last provider. None of these packages is
enrolled in Seikika's release catalog or enabled by default.

## Allocate a load balancer before merging

FinOps owns this example standard. Every Kubernetes LoadBalancer Service must carry
the owning product's approved budget label. Read [the executable rule](chargeback.yaml)
before writing Terraform. Confirm the actual budget with the product owner. For a
checkout service the declaration inside the Service resource looks like this.

```hcl
metadata {
  name      = "gateway"
  namespace = "shop-0"
  labels    = { "billing.example.com/center" = "checkout" }
}
```

Use the same gate for a fresh inventory snapshot and a complete Terraform plan.
The first command expects the independently reviewed scope plan used for capture.
Run the second check in a trusted job against the reviewed merge candidate. Supply
the policy and CLI from protected revisions. Keep plan generation isolated from
credentials and privileged jobs. A plan can include secrets.

Run these checks in separate jobs. Set TRUSTED to the protected Seikika checkout
and use a trusted PATH. In the inventory job run the following command.

```sh
python3 -B "$TRUSTED/integrations/cloud/gate.py" inventory kubernetes.json --plan kubernetes-plan.json
```

In the branch job stream the plan directly into the gate. Restrict the binary
plan to the job and remove it when the job finishes.

```bash
set -euo pipefail
terraform show -json plan.bin | python3 -B "$TRUSTED/integrations/cloud/gate.py" terraform -
```

Require exit 0 to merge in an opted-in repository. Exit 1 identifies a violation.
Exit 2 means coverage needs review. The gate checks every remaining supported Service
in the proposed state, including nested modules and previously existing resources.
It rejects empty service sets, unknown labels or types, incomplete plans and opaque
Helm or manifest resources. Use it for roots that manage Services with the HashiCorp
Kubernetes provider. It cannot discover resources hidden behind other providers,
provisioners, targeted plans or an untrusted plan generator. Generate a full plan
for the exact revision being reviewed. A rule pass confirms a recognized label.
The team still needs to verify that the budget actually owns the service.

## Supply the standard to a coding agent

Compile a reviewer checklist before editing and refresh it after a policy change.
Install the resulting guidance in a repository that has enabled this gate. The
compiled checklist assumes that CI already requires a passing result.
The [live exercise](../../experiments/cartography/NOTES.md) demonstrates the gate
with a new Git branch. It measures enforcement, leaving agent compliance untested.

```sh
seikika skills compile integrations/cloud/recipe.json --format review-rule
seikika skills compile integrations/cloud/recipe.json --format review-rule --check integrations/cloud/allocate-load-balancer.md
```
