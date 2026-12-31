# Cloud costs

Shows what each component costs to run, each month, from a JSON file that your own job writes. A page adds it up
by team and by component. It is the counterpart of Backstage’s Cost Insights plugin, which also has no source of
costs of its own. It holds settings and a page, and no standards.

## Write the costs

Each cloud bills in its own form, so the package reads one that a query over your bill can write:

```json
{
  "currency": "USD",
  "components": [
    {"name": "payments", "months": [{"month": "2026-10", "amount": 1200}, {"month": "2026-11", "amount": 1500}]}
  ]
}
```

List months from the oldest to the newest, and only those that are complete. The change against the month before
would mislead for half a month. `name` is the component’s name in the catalog, or `namespace/name`. A name that the
catalog does not hold adds nothing to the page, so its costs are missing from the total. Set `id` for another rule.

## Add the package

```yaml
include:
  - package: github:seikika/seikika/packages/tools/cloud-costs@REVISION
    with:
      url: https://costs.example.com/by-component.json
      auth: {bearer: "${secret:costs-token}"}
      owner: group:default/platform
```

Replace `REVISION` with the full ID of the commit you reviewed, run `seikika install` and `seikika validate`, then
restart the portal. **Cloud costs** is in the menu, at `#page/costs`. A reader sees the costs of the components
that they may see, and the totals add up only those.

To show the months on each component’s page too, place the block:

```yaml
display:
  pages:
    Component:
      sections:
        - id: cost
          after: what
          question: What does it cost to run?
          when: has(entity.cost.latest)
          blocks:
          - seikika/cost-trend: {text: "${entity.cost.latest} ${entity.cost.currency} in ${entity.cost.month}."}
```

The catalog holds the costs as `cost.latest`, `cost.month`, `cost.change`, `cost.currency` and `cost.months`, so a
scorecard can read them, such as `entity.cost.change <= 20.0`.

The page is JavaScript that runs as the reader, like the portal’s own. Review [`ui/costs.js`](ui/costs.js) before
you install it. The manifest describes [every setting](seikika-package.yaml), and
`seikika test packages/tools/cloud-costs/tests` checks the change between months.
[`examples/portal-pages`](../../../examples/portal-pages/README.md) shows both in a portal.
