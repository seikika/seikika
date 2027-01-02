---
title: Worked example — Follow an API across two companies
description: "An API owner checks which components in other companies consume their API after two deployments' duplicates are merged."
sidebar:
  label: Worked example
  order: 3
---

Acme plans a breaking change to its `identity` API. A search for `identity` alone could miss consumers at Initech, which registered the same API as `acme-identity`. How do you find everyone who needs advance notice?

The operator includes three Backstage deployments, lists Acme first and adds `api:initech/acme-identity: api:acme/identity` to `aliases`.

## Replay the fixture

[Install Seikika 0.23.0](/start/versions/#build-a-tagged-example) and check out the [v0.23.0 source](https://github.com/seikika/seikika/tree/v0.23.0). From the repository root, test the fixture and build a report from the same records, which the Backstage connector read from three catalogs served with responses captured from `@backstage/plugin-catalog-backend` 4.0.6.

```sh
seikika test packages/backstage/tests
seikika report packages/backstage/tests --fixtures -o html --out report.html
```

The test prints `18 passed, 0 failed`. The fixture portal has no scorecard, so the report shows only the catalog.

## Inspect the result

Open the generated report in a browser and find `api:acme/identity` in the catalog. Under **How does it fit in?**, `component:acme/identity-service` provides it and `component:initech/tps-reports` uses it. Initech catalogued that consumer against its own stub. The alias carried the reference to Acme’s API, and the stub is not a separate entity.

![The identity API's related entities in the Seikika fixture report: consumed by component:initech/tps-reports and provided by component:acme/identity-service](/packages/screens/backstage.png)

Before changing the API, contact the owner of `component:initech/tps-reports`, `group:initech/tps`. Its **Every field** section also links to the component’s page in Initech’s Backstage. Without the alias, the consumer would point at Initech’s stub, and Acme’s API would list no consumer from Initech.

[Package overview](/packages/backstage/) · [Parameter reference](/packages/backstage/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.23.0/packages/backstage/tests)
