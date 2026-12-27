---
availability:
  requires: [backstage-federation]
title: Backstage catalog
description: Map the catalogs of several Backstage deployments into one portal's kinds, with reviewed merges and one user per person.
sidebar:
  label: Overview
  order: 1
---

Include the Backstage package to turn the records of the [Backstage connector](/connectors/backstage/) into catalog entities: `Domain`, `System`, `Component`, `API` and `Resource`, plus the reserved `Group` and `User` kinds. Its rules read every entry of the connector. Declare one connector entry per Backstage deployment, and the package reads them all without your listing their names. [Pin and install a package](/packages/#pin-and-install)

## Configure the deployments

Copy the package include from the [parameter reference](/packages/backstage/reference/). Set `with.aliases` to your reviewed table of entities that two deployments catalogued under different IDs. For example, map `component:globex/shared-ui` to `component:acme/design-system`. Declare one connector entry per deployment in precedence order. When two deployments describe the same entity, the first entry wins.

```yaml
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

[Parameter reference](/packages/backstage/reference/) · [Connector settings](/connectors/backstage/reference/)

In the Next edition, the Git files connector can send the same records from `catalog-info.yaml` files, without a running Backstage. [Build a portal from catalog files](https://seikika.com/next/operators/catalog-files/)

## What each entity holds

| Seikika kind | From | ID |
| --- | --- | --- |
| `Domain`, `System`, `Component`, `API`, `Resource` | `backstage-domain` and the other matching record kinds | `<kind>:<deployment>/<name>`, with the namespace before the name when it is not `default` |
| `Group` | `backstage-group` | `group:<deployment>/<name>`, with the namespace before the name when it is not `default` |
| `User` | `backstage-user` | `user:<email>`, or `user:<deployment>/<name>` (with a namespace that is not `default`) for a user without one |

Every kind has `title`, `description`, `owner` (a group or user ID, from the `ownedBy` relation), `tags`, `backstageRef` and `backstageLink`. Components and APIs add `type`, `lifecycle` and `system`. Resources add `type`, `system` and `dependsOn`. A system adds `domain`. A component adds `subcomponentOf`, `dependsOn` and the relations to the APIs it provides and consumes, and an API lists its `providers` and `consumers`. Groups have `parent`, `members` as logins and `externalIds`. Users have `name`, `email` and `externalIds`.

The IDs and references of domains, systems, components, APIs, resources and groups pass through `aliases`, so references to a merged entity follow the merge. People merge by email instead, without an alias. The package binds the reserved `Group` and `User` kinds, so a portal that binds them itself cannot include it.

In the Next edition, an API's definition shows as its documentation. To add TechDocs, declare a Git files connector with `documents: true` and set `with.techdocs` to the deployment that catalogs those repositories. [Show documentation in a portal](https://seikika.com/next/operators/documentation/)

In the Next edition, a component also has `kubernetes`, the workload selection from its `backstage.io/kubernetes-*` annotations. Declare a Kubernetes connector to show those workloads on the component's page, and set `with.workloadsFacet` to `owner` to limit them to its owners. Set `with.workloadsNamespaces` to fix the one namespace each component may show. Set `with.workloadsLogs` to say who may also read their logs; by default nobody can. [Show Kubernetes workloads](https://seikika.com/next/operators/kubernetes/)

In the Next edition, every entity has `backstage`, which keeps the rest of its `metadata` and `spec`, without the names of other entities. Every kind except users also has `annotations`, its Backstage annotations as they are. For groups they are in `backstage.annotations`. The [tool packages](https://seikika.com/next/operators/tool-panels/) read the annotations of a component to show builds, incidents and code quality on its page. A domain also has `subdomainOf`, an API has `dependsOn`, and `dependsOn` can name APIs and systems.

In the Next edition, a user's `externalIds` can hold their GitHub account ID from the `github.com/user-id` annotation, so they can [sign in with GitHub](https://seikika.com/next/operators/browser-sign-in/#sign-people-in-with-github). Set `with.githubIds` to the one connector entry you trust to say whose account is whose. Whoever can edit a user there decides who signs in as them. If several deployments describe the same person, declare the trusted one first.

## Verify the mapping

From the Seikika checkout root, run the package’s fixture test. It reads what the connector read from three catalogs served with responses captured from `@backstage/plugin-catalog-backend` 4.0.6.

```sh
seikika validate packages/backstage/tests
seikika test packages/backstage/tests
```

The test prints `17 passed, 0 failed`. In your own portal, run `seikika validate` and open one entity you know from each deployment. Check its owner and `backstageLink` before you add a scorecard. [Package source](https://github.com/seikika/seikika/tree/main/packages/backstage) · [Three-deployment example](https://github.com/seikika/seikika/tree/main/examples/backstage-federation)
