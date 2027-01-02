# seikika-connector-backstage

This connector reads a Backstage software catalog through its Catalog REST API, the seam
Backstage keeps stable (one breaking change for consumers since December 2024, against 54 in its
plugin APIs: [backstage-compatibility.md](../../docs/design/backstage-compatibility.md)). It only
reads, loads no Backstage code, and works against any Backstage whose catalog serves
`/api/catalog/entities/by-query`.

Declare one connector entry per Backstage deployment. Each entry keeps its own snapshot,
freshness and precedence, so a deployment that is down goes stale on its own, and the order the
entries are declared decides whose claims win. The [Backstage package](../../packages/backstage/README.md)
maps every entry's records into Backstage's kinds with rules such as
`from: '*/backstage-component'` ([mapping every entry of a connector](../../docs/decisions/D01M96RQE7Z3Y49AQTJZNDGBAZ7.md)).

| Key | Meaning |
| --- | --- |
| `deployment` | Required. This deployment's label in record ids and data, usually the entry's name: lowercase letters, digits and hyphens |
| `url` | Required. The Backstage backend's base URL; the catalog API is under `/api/catalog` |
| `token` | A bearer token, such as a static `backend.auth.externalAccess` token restricted to the catalog. It must be allowed `catalog.entity.read`. Surrounding whitespace is trimmed. Never written to a record or message |
| `uiUrl` | The Backstage app's URL, for each record's `link` |
| `kinds` | The Backstage kinds offered as record kinds. Default Component, API, System, Domain, Resource, Group and User; add others, such as `Template`, to read them |
| `allowEmpty` | Accept a catalog with no entities and no users. Default false: Backstage answers a token denied `catalog.entity.read` with an empty list, not an error, and reading that as the catalog would remove every entity |

- Each Backstage kind is a record kind, `backstage-<kind>` lowercased: `backstage-component`,
  `backstage-api` and so on. The entry's `records` choose which are read.
- A record is one entity, keyed `<deployment>:<kind>:<namespace>/<name>` (lowercased). The data
  is the entity as Backstage serves it, plus `deployment`, `ref`, `namespace`, `name`, `slug`
  (`<deployment>/<name>`, with the namespace when it is not `default`), `link`, and each
  relation's parsed `target` with its `slug`.
- A user, and each relation to one, carries a `login`: the user's email, lowercased, or the slug
  when the user has none. Users are listed for this whether or not the entry reads them, and a
  refresh looks each related user up, so the same person in two deployments has one login.
- A resync pages `GET /entities/by-query` with Backstage's cursor and closes each kind's snapshot
  only after the last page. A failed page, an HTML answer from a proxy, a refused token, an empty
  catalog (unless `allowEmpty`), an empty page that still has a cursor, a repeated cursor or a rate
  limit fails the read and closes nothing, so no entity is removed.
- A refresh by `external_ids` reads `GET /entities/by-name/{kind}/{namespace}/{name}`. Only
  Backstage's own `NotFoundError` is `not_found`; another 404 is an error. Backstage answers a
  token without `catalog.entity.read` with the same `NotFoundError`, so before the first
  `not_found` of a refresh the connector lists one entity: if it sees none, and `allowEmpty` is not
  set, the ids are errors, not deletions.
- A permission policy that hides some kinds but not users still passes both checks, and those
  kinds read as empty. Give the token `catalog.entity.read` for every kind the entry reads.

```sh
seikika connector drive --kinds backstage-component,backstage-group \
  --config '{"deployment":"acme","url":"https://backstage.acme.example","token":"…"}' \
  -- seikika-connector-backstage
```

Run `scripts/backstage-acceptance.sh` for the conformance kit and the
[three-company example](../../examples/backstage-federation/README.md) against the test suite's
stand-in, which serves entities a real `@backstage/plugin-catalog-backend` 4.0.6 served; with
`BACKSTAGE_URL` and `BACKSTAGE_TOKEN`, against a real Backstage.

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Import a Backstage catalog](https://seikika.com/connectors/backstage/)
- [Connector source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-backstage/src)
