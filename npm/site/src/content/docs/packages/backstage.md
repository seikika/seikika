---
title: Backstage catalog
description: Map the catalogs of several Backstage deployments into one portal's kinds, with reviewed merges and one user per person.
sidebar:
  label: Overview
  order: 1
---

Include the Backstage package to turn the records of the [Backstage connector](/connectors/backstage/) into catalog entities: `Domain`, `System`, `Component`, `API` and `Resource`, plus the reserved `Group` and `User` kinds. Its rules read every entry of the connector. Declare one connector entry per Backstage deployment, and the package reads them all without your listing their names. [Pin and install a package](/packages/#pin-and-install)

## Configure the deployments

Add the package and one connector entry per deployment to your portal manifest. Declare the entries in precedence order: where two deployments describe the same entity, the first entry declared wins. Set `aliases` to your reviewed table of entities that two deployments catalogued under different IDs.

```yaml
include:
  - package: github:seikika/seikika/packages/backstage@v0.7.0
    with:
      aliases:
        component:globex/shared-ui: component:acme/design-system
connectors:
  - name: acme
    package: builtin:backstage
    runtime: in-image
    config:
      deployment: acme
      url: ${env:ACME_BACKSTAGE_URL}
      token: ${secret:acme-backstage-token}
    records: &records
      - backstage-api
      - backstage-component
      - backstage-domain
      - backstage-group
      - backstage-resource
      - backstage-system
      - backstage-user
  - name: globex
    package: builtin:backstage
    runtime: in-image
    config:
      deployment: globex
      url: ${env:GLOBEX_BACKSTAGE_URL}
      token: ${secret:globex-backstage-token}
    records: *records
```

The package is available since Seikika 0.7. [Install](/start/install/#install-a-connector) `seikika-connector-backstage` from the same release. [Parameter reference](/packages/backstage/reference/) · [Connector settings](/connectors/backstage/reference/)

## What each entity holds

| Seikika kind | From | ID |
| --- | --- | --- |
| `Domain`, `System`, `Component`, `API`, `Resource` | `backstage-domain` and the other matching record kinds | `<kind>:<deployment>/<name>`, with the namespace before the name when it is not `default` |
| `Group` | `backstage-group` | `group:<deployment>/<name>`, with the namespace before the name when it is not `default` |
| `User` | `backstage-user` | `user:<email>`, or `user:<deployment>/<name>` (with a namespace that is not `default`) for a user without one |

Every kind has `title`, `description`, `owner` (a group or user ID, from the `ownedBy` relation), `tags`, `backstageRef` and `backstageLink`. Components and APIs add `type`, `lifecycle` and `system`. Resources add `type`, `system` and `dependsOn`. A system adds `domain`. A component adds `subcomponentOf`, `dependsOn` and the relations to the APIs it provides and consumes, and an API lists its `providers` and `consumers`. Groups have `parent`, `members` as logins and `externalIds`. Users have `name`, `email` and `externalIds`.

The IDs and references of domains, systems, components, APIs, resources and groups pass through `aliases`, so references to a merged entity follow the merge. People merge by email instead, without an alias. The package binds the reserved `Group` and `User` kinds, so a portal that binds them itself cannot include it.

## Verify the mapping

From the Seikika checkout root, run the package’s fixture test. It reads what the connector read from three catalogs served with responses captured from `@backstage/plugin-catalog-backend` 4.0.6.

```sh
seikika validate packages/backstage/tests
seikika test packages/backstage/tests
```

The test prints `8 passed, 0 failed`. In your own portal, run `seikika validate` and open one entity you know from each deployment. Check its owner and `backstageLink` before you add a scorecard. [Package source](https://github.com/seikika/seikika/tree/main/packages/backstage) · [Three-deployment example](https://github.com/seikika/seikika/tree/main/examples/backstage-federation)
