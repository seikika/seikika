# Can one company rule follow a fix into the next branch?

**Yes, for the Service case we exercised.** A live Kubernetes inventory showed
an unallocated load balancer. The same Seikika scorecard rejected a second
one in a real Terraform plan. Keep this as an opt-in gate for a team pilot.
The trial also verified a binding removal through a PostgreSQL-backed restart.
Broader replacement needs live coverage for the other providers and tests of
larger changes. No cloud account or production branch protection changed.

## Review scope

The review compared each surface against a positive case, a failure case and
what the observation could miss. A false approval or a lost finding has the
highest impact. That put incomplete evidence and durable removal ahead of
package combinations and performance.

| Surface | Positive control | Failure to detect | Remaining unknown |
| --- | --- | --- | --- |
| [Plan and inventory](test_hardening.py) | Repaired budget | Missing change, opaque resource, unresolved label, conflicting report | Provenance of a real CI plan |
| [History and refresh](persistence.py) | Grant restored | Stale finding after removal or restart | Bulk deletion holds and concurrent kinds |
| [Provider packages](test_inventory.py) | Reconciled identities | Wrong scope, incomplete pages, stale source | Permissions in real accounts |
| [Traversal](../../crates/seikika-derive/src/traversal.rs) | Exhaustive small graphs | Wrong reverse edge, overflow, stale cached adjacency | Production fan-out |
| [Comparison](recheck.py) | Expected identity multiset | Dropped or changed result | Matched durable performance |

## What happened

| Check | Observed result | What this establishes |
| --- | --- | --- |
| Inventory before repair | Gateway failed, default Service passed | One missing allocation among two Services |
| Label gateway with checkout and collect again | Both passed | Live remediation was observable |
| Baseline Terraform on main | Gateway passed | A compliant declaration survives the same rule |
| Remove the imported gateway label | Update blocked, exit 1 | The gate catches a regression on an existing Service |
| Plan a destroy of the only Service | Unknown, exit 2 | No remaining Service to score |
| Add extra on new-balancer | Extra failed, gateway passed, exit 1 | The gate identifies the new address |
| Give extra the fulfillment budget | Both passed, exit 0 | The suggested repair works |
| Defer the budget to a generated ID | Unknown, exit 2 | An unresolved value cannot grant approval |

[Raw decisions](live-results.json) · [Executable rule](../../integrations/cloud/chargeback.yaml) ·
[Gate and adoption instructions](../../integrations/cloud/README.md#allocate-a-load-balancer-before-merging)

Checkout and fulfillment are example budgets. FinOps would choose real values
and verify ownership. The two evidence readers convert a Service to its source
identity, type and allocation. Only the scorecard decides whether that allocation
is acceptable. A successful report command can contain failed scores, so the
gate verifies the complete subject set and inspects each rule. Unknown input
returns 2. A branch cannot clear a finding by removing a planned row from the
change list. The check also looks at planned values in nested modules.

The disposable trial imported the repaired Service from the local API into
Terraform state in a fresh Git repository. The baseline passed the billing
rule while Terraform still planned an update. This leaves other differences
between desired and observed state open. The trial never applied Terraform.
It copied a compiled checklist into AGENTS.md before branching and checked
it against the protected source. Whether this changes an agent's first draft needs a
separate authoring study. The gate remains necessary.

## Six implementation findings

1. **Live Kubernetes.** A disposable API server and etcd returned 3 Pods, 2 Services,
   42 service accounts, 8 Roles, 8 RoleBindings, 64 ClusterRoles and 45
   ClusterRoleBindings. The bare server seeds controller bindings without their
   accounts. The fixture creates those accounts so the connector can keep
   rejecting unresolved subjects. The selected API pod retained its separate
   ConfigMap review flag after the billing fix. The internal job and the selected
   pod without the grant stayed clear. There were no nodes, workload execution,
   public endpoints or billing events. Selector matches describe intent.
2. **AWS.** The [connector](../../integrations/cloud/packages/cloud-aws/README.md)
   projects the instance, subnet, VPC and security groups, and follows the
   profile and IAM role to managed policy references. A mismatched region,
   VPC, profile or role stops replay. The optional read path uses AWS CLI.
   Tests used simulated responses, including a role outside the account.
3. **Resident execution.** The [Python adapter](../../integrations/cloud/packages/cloud-inventory/stdio.py)
   uses the v1 SDK. The preparation hook reads a snapshot once before any
   kind completes. A failed preparation can recover on the next request.
   All four adapters passed the CLI conformance suite. The ordinary runner
   remains the default. The Rust example keeps one engine per manifest.
   Every tick still exchanges a complete batch.
4. **Shared identity.** The common principal, binding and permission reference
   retain provider, scope and boundary. The first draft broke independent
   Azure and GCP adoption because their declarations omitted the new kinds.
   Both now support opt-in direct assignments and run with IAM off. Two same-name
   subjects remain separate. Neither the shared graph nor the Kubernetes
   review predicate computes effective authorization.
5. **Graph size.** A role edit changes 72 complete paths. All 5,376 cached
   walks in the large warm run could reuse adjacency while the returned paths
   still changed. Reusing the walks alone does not guarantee lower latency.
6. **Outside infrastructure.** The [Backstage fixture](../../packages/backstage/tests/catalog.test.yaml)
   resolves Initech's reports component through an aliased API to Acme's identity
   service. The provider has no suppliers in this example. All nine fixture
   assertions, the guide build and the browser check passed. The first site build
   lacked generated playground data. Rebuilding the site's data assets fixed it.

## What broke at the boundaries

- A collection floor can pass even when a later report drops a workload.
  The [ledger](../../integrations/cloud/packages/cloud-inventory/ledger.py)
  now matches the two report projections, per-scope totals and workload IDs.
  Scope timestamps reject stale or reordered observations before advancing history.
  Empty inputs, malformed settings, duplicate JSON keys and partial pages have
  negative controls. In a clean four-source portal, the first report produced
  seven finding keys and an identical second report produced no change.
- A missing completion marker can coexist with old records in a running
  process. The SDK recovery test checks the next resync after an invalid
  snapshot. The [server test](persistence-results.json) used a resident
  connector with a two-second refresh, verify mode and PostgreSQL 16.2.
  Removing one of four bindings cleared the path. A query while Seikika was
  stopped found exactly the three remaining inputs. After restart the path
  stayed absent, then returned on restore. This small change stayed below
  bulk deletion safeguards. Kinds synchronize separately. Wait for each
  required kind before interpreting a cross-kind result.
- A whole-graph rebuild can hide a cache error. All 512 directed three-vertex
  graphs, three roots and eight directional patterns yielded 12,288 three-step
  comparisons against a direct edge scan. Separate incremental tests exercise
  deletion, reorder, repair and cyclic paths. The budget allows 16,384 edge
  visits. Exceeding it produces an unset field and a diagnostic. See the
  [cross-catalog example](../../integrations/cloud/examples/README.md).
- Optional packages have to work independently. Fresh portals exercised all
  15 nonempty provider combinations. The direct assignment examples include
  same-name subjects across providers and cross-namespace service accounts.
  Unknown policies, omitted tenants and inherited access remain outside the
  evidence. The [operator guide](../../integrations/cloud/OPERATIONS.md)
  gives the exit codes and recovery steps.

## Side-by-side replay

The [registered task](proposals.json) uses 32 and 256 synthetic namespaces.
Each has three selectors over eight worker pods and a default-account pod,
one unselected job, two accounts, three bindings and one role. Odd namespaces
split the resource and verb across rules. The first role alternates get and
update. This exercises fan-out and shared identities without claiming a sampled
production distribution.

Both pipelines matched the complete expected multiset of Service, Pod, account,
binding and role identities on all ten snapshots in each run. Rust also compared
the entire full and incremental derived states every tick. The independent
reviewer replayed [controls](scale-controls.json) and checked stale results,
a wrong binding and a missing path. All three variants failed grading.

Warm medians in milliseconds on the [quiet repeat](scale-results.json), four
refreshes after the initial load. Entity counts refer to Seikika.

| Entities | Exact paths, grant / revoke | Connector resync | Full Rust | Incremental Rust | Seikika verification harness | Cartography + Neo4j |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,089 | 1,152 / 1,080 | 14 | 27 | 21 | 74 | 307 |
| 8,705 | 9,216 / 9,144 | 139 | 260 | 304 | 800 | 3,293 |

The Seikika harness includes Python resync, JSON transfer, both Rust engines,
equality and output extraction. Cartography includes official transforms,
Neo4j writes, Cypher and the same rule-level filter used in the
[earlier comparison](README.md). In-memory derivation excludes durable storage.
The intervals overlap, so do not add columns or infer a product speed ratio.
The exercise bypasses the API server, durable Seikika store and UI. No network
fetch, daemon startup, dependency imports or fixture writes enter those timings.

The [first run](scale-busy.json) overlapped a site build. Warm full vs incremental
medians were 48 vs 35 ms and 416 vs 312 ms. The repeat ran after that build
finished. The large comparison changed direction. Refresh order also coincides
with grant vs revoke direction. **Keep full derivation as the default.** Profile
batch encoding, cache bookkeeping and copying separately before changing it.
The earlier fresh debug CLI comparison favored Cartography in eight of nine
workloads. These new resident measurements answer a different question.

### Replay after hardening

The [new run](verification.json) reproduced all 54 arm results from the
27 paired loads and all ten resident snapshots. The [checker](recheck.py)
compares the recorded task coordinates, counts and result digests against the
originals. It also checks hashes for the core source, scripts, shared packages,
SDK, toolchain file and lockfile. This record covers selected source files.
It does not authenticate the checkout, installed binaries or external services.

Cartography had a lower fresh-load median in **all nine** cases this time.
Warm medians in milliseconds on this additional run follow the original
timing definitions.

| Entities | Resync | Full Rust | Incremental Rust | Seikika verification harness | Cartography + Neo4j |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,089 | 13 | 36 | 18 | 83 | 247 |
| 8,705 | 117 | 152 | 137 | 506 | 2,394 |

The second reversal at the larger size reinforces the decision to keep full
derivation. Treat this as a correctness regression check. Equivalent database
work, randomized update direction and representative provider fetches are
still needed for a performance decision.

## Reproduce

Build the [matching CLI and source packages](../../integrations/cloud/README.md).
Use Python with PyYAML. For the local exercise put kubectl and kube-apiserver
1.31.0, etcd 3.5.17, Git, OpenSSL and Terraform 1.10.5 on PATH. Supply HashiCorp
Kubernetes 2.36.0 through Terraform init or a filesystem mirror. Run on a private
disposable host with free loopback ports 16443, 22379 and 22380. The fixture uses
temporary client certificates and an isolated kubeconfig. Local etcd uses plain
HTTP. The helper stops both child processes on exit.

```sh
python3 -B -m unittest discover -s experiments/cartography -v
PYTHONPATH=extensions/connectors/python python3 -B -m unittest discover -s extensions/connectors/python/tests
python3 -B experiments/cartography/live.py --disposable-demo
python3 -B experiments/cartography/live.py --terraform
pnpm --silent verify:package backstage
```

The Terraform-only command skips the live import, label removal and destroy
cases. It still needs the provider. The Kubernetes command imports the repaired
Service, then deletes its temporary workspace on exit. Compare the JSON with
[live-results.json](live-results.json). The seeded object counts can vary by
Kubernetes release.

For the restart test, use a non-root user on a private disposable host with
PostgreSQL 16 tools on PATH, including initdb, postgres, pg_ctl and psql. The
script creates its own cluster, uses a private Unix socket with local trust and
starts a loopback development API. It stops both processes on normal exit.
Compare the result with [persistence-results.json](persistence-results.json).

```sh
python3 -B experiments/cartography/persistence.py
```

Verify the saved comparison locally without database credentials.

```sh
python3 -B experiments/cartography/recheck.py
```

For a fresh run, rebuild the matching CLI, runner and release example. Use the
[isolated Neo4j setup and Python dependencies](README.md#reproduce), including
REPLAY_PASSWORD, Cartography 0.145.0, Neo4j Community 5.26.0 and Java 21.
Reserve the database exclusively. The loaders create and remove fixture nodes.
The wrapper copies the inputs to a temporary directory and writes a new file.
It refuses an existing destination. An early copy omitted rust-toolchain.toml,
so the scale harness stopped before completion. The corrected wrapper includes
that pin. The saved run started again from the first load.

```sh
cargo build --locked --release -p seikika-derive --example inventory
seikika skills check .seikika/author-benchmark/recipe.json proposal:cartography-scale
out=$(mktemp -d)
python3 -B experiments/cartography/recheck.py --replay "$out/verification.json"
```

The test ran on e89298c4 with the accompanying checkout changes, Rust 1.97 and
Python 3.12.14. Cartography's supported test matrix starts at Python 3.13.

## Verification handoff

The four registered proposals reached challenged with fresh independent passes
for their bounded output claims. Independent review reproduced the controls and
challenged missing, duplicated, substituted and stale identities. Both original
outcome records passed the claims check in an isolated Git fixture. No participant
preference was measured.

| Check | Result |
| --- | --- |
| Inventory, gate, ledger and comparison suite | 31 tests passed, including 74 CLI conformance checks across four adapters |
| Python SDK and original security catalog POC | 13 and 10 tests passed |
| Rust API, connect, runner, derive, expression and model | 446 passed, one release-only rewrite skipped |
| Store, including separate PostgreSQL publication and migration runs | 34 plus 12 passed |
| Backstage and reference portal | 9 and 23 fixture assertions passed, plus reference authorization checks |
| Rust and Python validator parity | 71 checks, zero mismatches |
| Disposable Kubernetes and PostgreSQL runs | Reproduced the saved decisions and restart output byte for byte |

Rust formatting, Clippy on derive, expression and model with all targets, Ruff
and affected YAML formatting passed. The Backstage guide had a site browser
check. The repository writing profile selected zero files in the experiment and
integration directories. The full repository ratchet and coverage campaign
remain outside these targeted checks.

Before retiring an existing check, compare real inventory in each account and
region, exercise large deletions and failed refreshes, and require the gate
on a trial merge in the intended CI system. Keep the rollout scoped to questions
where those observations agree.
