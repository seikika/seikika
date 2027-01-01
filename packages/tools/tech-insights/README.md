# The facts of Backstage’s Tech Insights

Reads the newest facts that Tech Insights holds about each component, so that a scorecard here can check them. The
fact retrievers stay in Backstage. It holds settings and no code or standards.
[Keep your Tech Insights checks](https://seikika.com/next/operators/tool-panels/#keep-your-tech-insights-checks)

1. Store `backstage-token`, a static token of the Backstage backend, in your
   [secret store](https://seikika.com/operators/secrets/).
2. Include the package. Replace `REVISION` with the full ID of the commit you reviewed.

```yaml
include:
  - package: github:seikika/seikika/packages/tools/tech-insights@REVISION
    with:
      url: https://backstage.example.com/api
      retrievers: entityOwnershipFactRetriever, coverage
      owner: group:default/platform
```

3. Run `seikika install` and `seikika validate`, then restart the portal. A rule reads a fact as
   `entity.techInsights.retrievers.coverage.facts.coverage`.

The package needs a portal whose components come from Backstage. If their ids are not `component:NAMESPACE/NAME`, set
`id`. The manifest describes [every setting](seikika-package.yaml). `seikika test packages/tools/tech-insights/tests`
checks a rule that passes, one that fails and one whose retriever has no answer.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `retrievers` and the latest facts per entity.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/tools/tech-insights/tests` and inspect the 3 fixture checks.
This check covers Tech Insights backend 3.4.0 fixture. Verify other provider versions separately.
A missing retriever result cannot establish compliance. Inspect the observation time.
