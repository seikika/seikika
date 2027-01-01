# seikika-surface-backstage

This surface answers Backstage's Catalog REST API from a Seikika portal, so a Backstage
frontend, `@backstage/catalog-client` or any script written against `/api/catalog` reads the
portal instead of a Backstage backend. It is a surface
([surfaces.md](../../docs/design/surfaces.md), [serving other APIs](../../docs/decisions/D01M96X8TGAM7WXTFXRARRX1PCQ.md)): `seikika serve`
runs it behind `/x/<name>/`, and it reads `/v1` as each caller, so the portal's authorization
decides what each caller sees. It holds no credential and loads no Backstage code.

```yaml
surfaces:
  - name: backstage
    package: builtin:backstage
    config: {origin: acme-group}
```

Point a client at `<portal>/x/backstage/api/catalog`.

| Key | Default | Meaning |
| --- | --- | --- |
| `origin` | `portal` | Named in each entity's `backstage.io/managed-by-location`, as `seikika:<origin>` |
| `deployment` | none | The `deployment` of a Backstage connector entry in the portal. Its entities keep the references they have in that Backstage, users and other namespaces included, and `spec` has the same keys and spellings as the descriptor |
| `maxAge` | `30` | Seconds a caller's catalog is reused while the portal's snapshot is unchanged, so also how long a permission the caller lost can still show |
| `kinds` | API, Component, Domain, Group, Resource, System, User | The portal's kinds to serve, or `"*"` for every kind, Seikika's own included |

| Endpoint | Behavior |
| --- | --- |
| `GET /entities` | Backstage's filter grammar, `fields`, `order`, `offset` and `limit` |
| `GET /entities/by-query` | The same, with cursors, `orderField` (entities that lack it are left out) and `fullTextFilterTerm` |
| `POST /entities/by-refs` | In order, `null` for a ref the caller cannot see |
| `GET /entities/by-name/{kind}/{namespace}/{name}[/ancestry]`, `GET /entities/by-uid/{uid}` | One entity |
| `GET /entity-facets` | Counts per value |
| `POST /refresh` | Asks the portal to re-read the entity, as the caller |
| Every write | 501: a portal's sources are where its catalog is written |

- `POST /entities/by-query` and `POST /entity-facets`, which take a predicate `query`, answer `501`.
- With `deployment`, a relation to an API that Backstage names and does not have stays.
- With `deployment`, entities of that Backstage keep its references, and two of its people whom the
  portal merged by email both resolve to the one user. `spec` spells references as the descriptor
  does, lacks what the descriptor lacks, and filters match what they match in Backstage.
- Otherwise an entity id `<kind>:<a>/<b>` becomes the ref `<kind>:<a>/<b>`; deeper ids join the outer parts
  into the namespace, and a person `user:<login>` is `user:default/<login>` with characters
  Backstage forbids replaced. Two ids that sanitize alike get distinct names, the second with a
  hash suffix.
- Fields become `spec`, with ids the caller may see written as refs; `title`, `description` and
  valid `tags` go to `metadata`, and so do the annotations, links, labels and other metadata of an
  entity that came from a Backstage. API definitions are read when the answer shows them. Groups get `profile`, `members` and `children`; users get
  `profile` and `memberOf`.
- Relations and references get Backstage's types, both ways: `ownedBy`/`ownerOf`,
  `partOf`/`hasPart`, `childOf`/`parentOf`, `hasMember`/`memberOf`, `providesApi`/`apiProvidedBy`,
  `consumesApi`/`apiConsumedBy`, `dependsOn`/`dependencyOf`. Only entities the caller may see are
  related, except that an owner, system, domain, parent or dependency can also be missing, because the field
  names it.
- For other entities, filters accept a reference in full, or as short as a descriptor may write it.
- Annotations carry `seikika.com/id`, `seikika.com/snapshot`, each field's source as
  `seikika.com/source.<field>`, and in `seikika.com/defaulted` any field Backstage requires that
  the surface filled in.

`scripts/backstage-acceptance.sh` serves the
[three-company example](../../examples/backstage-federation/README.md) and reads it back through
this surface; with `BACKSTAGE_NODE_PATH`, through Backstage's own client and validators.

- [Serve a Backstage catalog from Seikika](https://seikika.com/connectors/backstage/surface/)
- [Source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-surface-backstage/src)
