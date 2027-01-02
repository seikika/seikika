# Service inventory

[Import a service inventory](https://seikika.com/packages/service-inventory/).

Use the runner with `seikika-facts` to list services declared in Git. Build the connector and CLI from the same checkout. Vendor this package or pin it with the normal package workflow. [Package guide](../../npm/site/src/content/docs/packages/service-inventory.md)

```yaml
include:
  - package: packages/service-inventory
    with: {root: .}
```

Use this package or the full `service-catalog` package in a portal. Both declare `Service`. The smaller package reads `catalog/services.yaml` relative to `root`, which defaults to the working directory of `seikika report`.

```yaml
- id: checkout
  title: Checkout
  owner: group:payments
  lifecycle: production
  repository: repository:gitlab/gitlab.com/42
```

Use one unique, stable lowercase slug per service. Keep the slug when you rename a service or its repository. Use `experimental`, `production`, or `deprecated` for `lifecycle`. The optional `repository` is a catalog ID, and `owner` identifies the accountable team in the catalog. The portal's authorization policy governs access.

Run `seikika test packages/service-inventory/tests` from the source checkout to replay service records. In a live report, `seikika-facts` reads the declarations on disk. Review changes to the inventory file in Git and check the connector diagnostics if a declaration is missing.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `root` and services discovered under a repository root.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/service-inventory/tests` and inspect the 2 fixture checks.
This check covers local service inventory. Verify other provider versions separately.
Undeclared services are invisible. Compare discovered names with the deployment inventory.
