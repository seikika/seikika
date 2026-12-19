# Inventory contract

Use this package once with at least one source. Follow the [consumer walkthrough](../../README.md).
Each producer emits a cloud-scope record with a provider, title, Unix observation time,
counts and expected resource count. Each cloud-resource record includes the provider,
category, native ID, title, region, scope ID and owner. IDs include provider and scope.
The coverage rule counts the module's RESOURCES kinds, defaulting to the first
entry in KINDS. Other entries supply relationship evidence.

The host loads a reviewed Python provider module. Implement fetch, counts and normalize
as in [AWS](../cloud-aws/collect.py). A custom connector can emit the same records.
Declare all five shared kinds even when assignment collection is disabled. The host checks exact scopes, bounds freshness to 900 seconds, requires
per-kind minimums, rejects duplicate resource IDs and checks every optional requiredIds
entry. The checks cannot detect omitted scopes outside the plan. Plans and owner
assignments should have a different review path from captured inputs.

The local ledger accepts full JSON reports from this model. It stores runs and logical
finding keys in SQLite. For ordinary checks the identity is scorecard, rule and entity.
For access review it adds the Service, account and binding-to-role pair. Ownership and
evidence order do not affect the key. Recreating a resource under the same name can
reuse its identity. This version tracks observations, without adjudicating remediation.
Use full reports from a trusted job. The ledger checks that scores and results agree,
that each scope contains the reported resource count and that the workload IDs match
the Kubernetes inventory. It rejects fixtures, skipped connectors, unknown decisions,
failed reconciliation, empty inventories and changed scope sets.

Each accepted report records the observation time per scope. Future timestamps, input
older than 900 seconds and observations earlier than the previous one are rejected.
Replaying the same fresh report is allowed. After upgrading, regenerate reports with
the current fragment so both coverage values are present. The first accepted report
establishes the time baseline for a ledger created with an older version. Use a new
ledger after a scope or policy change. The ledger cannot authenticate reports or
recover evidence that was missing at collection. Exit 0
means unchanged, 1 means a change, and 2 means rejected input. A disappeared path is
reported as noLongerObserved. Confirm it independently before closing a finding.

## Compare direct assignments

CloudPrincipal, CloudGrant and CloudPermission represent the subject, binding with
its boundary, and provider permission reference. A two-hop walk returns the
boundary, binding and role or policy name. IDs include provider and scope.
Two principals called reader in unrelated tenants remain distinct. An assignment
has no universal interpretation across providers. Kubernetes contributes direct
ServiceAccount bindings. AWS contributes IAM roles and attached managed policies.
Google Cloud and Azure require explicit IAM options. Empty assignment results
cannot certify absence of privileges. Consult the protected collection options.

## Keep an adapter resident

The default package runner still launches a fresh command. To keep a Python source
alive, use the matching checkout SDK on PYTHONPATH and launch
`python3 -B cloud-inventory/stdio.py` from the copied package root under a v1 host.
Set SEIKIKA_CONNECTOR_CONFIG to a JSON object. Set adapter, plan and snapshot to
trusted paths, and records to the connector's declared list from its fragment.
The adapter and plan load at startup. Restart after changing either. Atomically
replace the snapshot between resyncs. Each command reads and validates it once
for all requested kinds. Failed reads produce no completion markers for the
snapshot. The host must check the terminal status.

Run `python3 -B experiments/cartography/test_extensions.py Evidence.test_connector_protocol`
from the checkout with PyYAML and Seikika installed for a working four-source example.
The [scale replay](../../../../experiments/cartography/scale.py) keeps both the
connector and Rust evaluation engine alive. Other languages can implement the
same [stdio contract](../../../../extensions/connectors/v1.md).
