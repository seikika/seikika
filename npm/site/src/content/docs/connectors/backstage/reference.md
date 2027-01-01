---
title: Backstage connector configuration
description: Settings, record kinds, the token a Backstage needs to issue, and likely failures for the Backstage connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

Declare one connector entry for each Backstage deployment. [Connector overview](/connectors/backstage/) · [Worked example](/connectors/backstage/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `deployment` | Required | This deployment’s label in external IDs and record data, usually the entry’s name. Lowercase letters, digits and hyphens, starting with a letter or digit. |
| `url` | Required | HTTP(S) base URL of the Backstage backend, without credentials, query or fragment. The connector calls the catalog API under `/api/catalog`. |
| `token` | Omitted | Secret-backed token, sent as a bearer token. The connector never writes it to a record or message. Without it, only a Backstage that lets anonymous callers read the catalog answers. |
| `uiUrl` | Omitted | Base URL of the Backstage app. When set, each record gets a `link` to the entity’s page, `<uiUrl>/catalog/<namespace>/<kind>/<name>`. |
| `kinds` | Component, API, System, Domain, Resource, Group and User | The Backstage kinds the entry offers as record kinds. Add a kind such as `Template` to read it. An empty list is refused. |
| `allowEmpty` | `false` | Accept a catalog with no entities and no users. Leave it off: Backstage answers a token without read permission with an empty list, and reading that as the catalog would remove every entity. |

An unknown or missing setting stops the connector before it registers, with an error that includes the setting’s name. A value of the wrong type is reported by its line and column, so the error never repeats a token.

## Issue a read-only token

Give Seikika a token that may only read the catalog. In Backstage’s `app-config.yaml`, a static external access token restricted to the `catalog` plugin does this. Keep the token in your secret store and pass it to Backstage and Seikika by reference. [Backstage service-to-service auth](https://backstage.io/docs/auth/service-to-service-auth/)

```yaml
backend:
  auth:
    externalAccess:
      - type: static
        options:
          token: ${SEIKIKA_CATALOG_TOKEN}
          subject: seikika-catalog
        accessRestrictions:
          - plugin: catalog
            permissionAttribute: {action: read}
```

Without `permissionAttribute`, the token can also register and delete locations.

If you narrow `accessRestrictions` by permission, keep `catalog.entity.read`. Backstage answers a token without it with an empty catalog, not an error, and the connector refuses an empty catalog unless `allowEmpty` is set.

## Declare the connector

Declare one entry per deployment, in precedence order. Where two deployments describe the same entity, the first entry declared wins. Each entry keeps its own snapshot and freshness, so a deployment that is down goes stale on its own. Include the [Backstage package](/packages/backstage/) to map the records into catalog kinds.

```yaml
connectors:
  - name: acme
    package: builtin:backstage
    runtime: in-image
    config:
      deployment: acme
      url: ${env:ACME_BACKSTAGE_URL}
      token: ${secret:acme-backstage-token}
      uiUrl: https://backstage.acme.example
    records: &records
      - backstage-api
      - backstage-component
      - backstage-domain
      - backstage-group
      - backstage-resource
      - backstage-system
      - backstage-user
    refresh:
      backstage-component: [external_ids]
      backstage-group: [external_ids]
  - name: globex
    package: builtin:backstage
    runtime: in-image
    config:
      deployment: globex
      url: ${env:GLOBEX_BACKSTAGE_URL}
      token: ${secret:globex-backstage-token}
      uiUrl: https://backstage.globex.example
    records: *records
```

Every offered kind supports a refresh by `external_ids`. Declare the ones your portal refreshes.

A running portal reads Backstage once, when the connector starts, unless you set `freshness`. Add an interval for each record kind to read it again on a schedule:

```yaml
    freshness:
      backstage-component: 15m
      backstage-group: 15m
      backstage-user: 15m
```

## Record kinds

Each Backstage kind is a record kind, `backstage-<kind>` in lowercase, and the entry’s `records` choose which are read. A record is one entity.

| Kind | External ID | Fields |
| --- | --- | --- |
| `backstage-<kind>` | `<deployment>:<kind>:<namespace>/<name>`, lowercase | The entity as Backstage serves it (`apiVersion`, `kind`, `metadata`, `spec`), plus `deployment`, `ref` (`<kind>:<namespace>/<name>`), `namespace`, `name`, `slug`, `link` when `uiUrl` is set, and `relations`. |
| `backstage-user` | The same | Also `login`: the user’s `spec.profile.email`, lowercase, or the slug when the user has none. |

The `slug` is `<deployment>/<name>`, with the namespace between them when it is not `default`, so slugs from two deployments never collide. Each relation has `type`, `targetRef` and a parsed `target` with `kind`, `namespace`, `name` and `slug`. A relation to a user also has the user’s `login`. The connector lists users on every resync to fill in these logins, even when the entry does not read `backstage-user`, so the same person in two deployments has one login.

## Reads and failures

A resync pages `GET /api/catalog/entities/by-query` with Backstage’s cursor and closes each kind’s snapshot only after the last page. A refresh reads `GET /api/catalog/entities/by-name/<kind>/<namespace>/<name>` for each ID. [Backstage Catalog API](https://backstage.io/docs/features/software-catalog/software-catalog-api/)

| Symptom | Cause and next step |
| --- | --- |
| `returned HTTP 401: … check the token and that it may read the catalog` | The token is missing, wrong or not allowed to read the catalog. Check the secret and the `externalAccess` entry. A 403 has the same hint. |
| `returned HTTP 200 without a JSON object; check that url is the Backstage backend` | `url` points at the Backstage app or a proxy page instead of the backend. Use the backend’s base URL. |
| `Backstage <deployment> entity list: could not connect` | The backend is down or unreachable. `seikika report` fails, and the error includes the deployment name. Pass `--skip <entry>` to report the other deployments. |
| `backstage-template is not offered` | The entry’s `records` name a kind that `kinds` does not offer. Add the kind to `kinds` or remove the record kind. |
| `listed no entities and no users … check that the token has catalog.entity.read` | Backstage returned an empty catalog, which is what it answers a token without read permission. Fix the token's `accessRestrictions`, or set `allowEmpty` if the catalog is empty. |
| `entity list page N is empty but has a next cursor` | Something between Seikika and Backstage, such as a cache, returned a truncated page. The read fails so that no entity is removed. |
| `token has characters an HTTP header cannot carry` | The connector exits before it registers. Whitespace around the token is trimmed; other control characters are refused. |
| `deployment must be lowercase letters, digits and hyphens` | The connector exits before it registers. Rename the deployment. |

A failed page, an HTML answer, a refused token, an empty catalog, a repeated cursor or a rate limit fails the whole read and closes no snapshot, so no entity is removed. On HTTP 429 or 503, the connector passes Backstage’s `Retry-After` header on to Seikika when Backstage sends one.

Only Backstage’s own `NotFoundError` reports an entity as not found. Another 404, such as a proxy’s, is an error.

Backstage gives a token without read permission the same `NotFoundError`, so before reporting the first missing entity of a refresh, the connector lists one entity. If that list is empty, the refresh fails with the `catalog.entity.read` message instead of removing anything. A policy that hides some kinds but not users reads those kinds as empty, so grant `catalog.entity.read` for every kind the entry reads.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-backstage/src) · [Example portal](https://github.com/seikika/seikika/tree/main/examples/backstage-federation) · [Portal manifest](/operators/manifest/)
