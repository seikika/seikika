---
title: Serve a portal as a Backstage catalog
description: Let Backstage frontends and catalog clients read a Seikika portal through Backstage's Catalog REST API, as each signed-in caller.
sidebar:
  label: Backstage surface
  order: 4
---

The Backstage connector reads Backstage catalogs into a portal. The Backstage **surface** does the reverse. It answers Backstage's Catalog REST API from the portal, so a Backstage frontend, `@backstage/catalog-client` or a script written for `/api/catalog` can read the merged catalog. The surface is read-only, and each caller sees only what the portal lets them see. [Connector overview](/connectors/backstage/) · [Surfaces](/operators/surfaces/)

This guide uses the three-company example and its saved fixtures, so it needs no Backstage. Install `seikika` and `seikika-surface-backstage` from the same release, in the same directory, and install `curl` and `jq`. Run the commands from the root of a Seikika source checkout, which holds the example. [Install Seikika](/start/install/)

## 1. Declare the surface

The example's manifest already declares it:

```yaml
surfaces:
  - name: backstage
    package: builtin:backstage
    config: {origin: acme-group}
```

## 2. Serve the example

In a first terminal, serve the fixtures without starting the connectors:

```sh
SEIKIKA_CONNECTORS=off seikika serve examples/backstage-federation --fixtures
```

The server listens on `127.0.0.1:8080`. Wait until its log shows `surface listening at /x/backstage/`; until then, surface requests get `503`. On a loopback address the server trusts the `x-seikika-user` header, so the commands below sign in as `ada`.

## 3. Read the catalog as Backstage serves it

In a second terminal, save the catalog's base URL in a variable, read one component by its Backstage reference, and print part of it:

```sh
catalog=http://127.0.0.1:8080/x/backstage/api/catalog
curl -s -H 'x-seikika-user: ada' -o tps-reports.json \
  "$catalog/entities/by-name/component/initech/tps-reports"
jq '{spec: (.spec | {owner, lifecycle, consumesApis}), relations}' tps-reports.json
```

```json
{
  "spec": {
    "owner": "group:initech/tps",
    "lifecycle": "deprecated",
    "consumesApis": ["api:acme/identity"]
  },
  "relations": [
    {"targetRef": "api:acme/identity", "type": "consumesApi"},
    {"targetRef": "group:initech/tps", "type": "ownedBy"}
  ]
}
```

Initech's component consumes Acme's identity API. Initech catalogued that API under its own name, and the operator's alias merged the two. In the same terminal, count lifecycles with Backstage's facets endpoint:

```sh
curl -s -H 'x-seikika-user: ada' \
  "$catalog/entity-facets?facet=spec.lifecycle&filter=kind=component"
```

```json
{"facets":{"spec.lifecycle":[{"count":4,"value":"production"},{"count":1,"value":"deprecated"},{"count":1,"value":"experimental"}]}}
```

Without the `x-seikika-user` header, the same request gets `401`, because the surface answers only callers the portal has signed in.

## 4. Point a Backstage client at it

Give the client the catalog's base URL, `<portal URL>/x/backstage/api/catalog`, and send each request as a signed-in caller. With `@backstage/catalog-client`, set this URL in `discoveryApi.getBaseUrl`. A deployed portal signs callers in through its identity-aware proxy or a [personal access token](/operators/access/).

## Configuration

| Key | Default | Meaning |
| --- | --- | --- |
| `origin` | `portal` | Named in each entity's `backstage.io/managed-by-location`, as `seikika:<origin>` |
| `deployment` | none | Added in 0.20. The `deployment` of a Backstage connector entry in the portal. Its entities keep the references they have in that Backstage, users and other namespaces included, and `spec` has the same keys and spellings as the descriptor |
| `maxAge` | `30` | Seconds a caller's catalog is reused while the portal's snapshot is unchanged, so also how long a permission the caller lost can still show |
| `kinds` | API, Component, Domain, Group, Resource, System, User | The kinds to serve, or `"*"` for every kind, Seikika's own included |

## What it answers

| Endpoint | Behavior |
| --- | --- |
| `GET /entities` | Backstage's filter grammar, `fields`, `order`, `offset` and `limit` |
| `GET /entities/by-query` | The same with cursors, `orderField` and `fullTextFilterTerm` |
| `POST /entities/by-refs` | In order, `null` for a reference the caller cannot see |
| `GET /entities/by-name/…`, `GET /entities/by-uid/…` | One entity |
| `GET /entities/by-name/…/ancestry` | The entity and its ancestors |
| `GET /entity-facets` | Counts per value |
| `POST /refresh` | Asks the portal's connectors to read the entity again |
| `POST /entities/by-query`, `POST /entity-facets` | From 0.20, these requests return `501`. Send the `GET` with `filter`, because the surface does not evaluate predicate queries |
| Every write, such as `POST /locations` | `501`: write to the Backstage catalogs or other sources the portal reads |

Each entity carries `seikika.com/id`, the portal's snapshot, and the source of each field as `seikika.com/source.<field>` annotations. From 0.20, an entity that came from a Backstage also has its own annotations, links and labels in `metadata`, and the `spec` fields and API definitions of its descriptor. People lack their annotations and labels.

A relation from an owner, system, domain, parent or dependency stays when its target is not in the catalog. With `deployment`, so does a relation to an API that Backstage names and does not have.

Backstage's names allow fewer characters than Seikika's IDs, so `component:acme/pay+api` is served as `component:acme/pay-api`. From the release after 0.22.0, when a caller sees several entities whose IDs lead to the same reference, each gets its own ending, such as `pay-api-e15242fb`, and the reference without an ending answers `404`. Adding an entity with a similar ID can therefore end a reference that a client has stored, and nothing reports it yet. With `deployment`, an entity takes the reference it has in that Backstage, even from another entity that had it before, so map `backstageRef` only from a source you trust.

References in `spec` are written in full, and a filter accepts them in full or as short as a descriptor may write them. With `deployment`, answers and filters use the spelling of the descriptor, as Backstage does.

If Backstage requires a field the portal lacks, the surface fills in `unknown` and lists the field in `seikika.com/defaulted`.

`scripts/backstage-acceptance.sh` serves this example over three stand-in Backstage deployments and reads it back through the surface. With `BACKSTAGE_NODE_PATH` set to a Backstage install's `node_modules`, it also reads the catalog with `@backstage/catalog-client` and checks every entity with Backstage's own validators.
