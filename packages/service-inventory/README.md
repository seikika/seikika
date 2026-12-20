# Service inventory

[Import a service inventory](https://seikika.com/packages/service-inventory/).

Use the runner with `seikika-data-facts` to list services declared in Git. Build the connector and CLI from the same checkout. Vendor this package or pin it with the normal package workflow. [Package guide](../../npm/site/src/content/docs/packages/service-inventory.md)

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

Run `seikika test packages/service-inventory/tests` from the source checkout to replay service records. In a live report, `seikika-data-facts` reads the declarations on disk. Review changes to the inventory file in Git and check the connector diagnostics if a declaration is missing.
