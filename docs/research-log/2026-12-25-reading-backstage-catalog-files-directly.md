---
date: 2026-12-25
---

# Reading Backstage catalog files directly

**Result: the files give the entities a running Backstage gives.** On the Backstage project's own
catalog, the git-files connector's `backstage` setting sent all 300 entities that the Backstage
connector read from Backstage 1.58.0, with the same IDs, owners and relations. Nine records differ,
each for a cause listed here.

| Difference | Records | Cause |
|---|---|---|
| Only in the files | 3 APIs | This Backstage reads from a local path, where it cannot resolve `$text`, so it refuses them |
| Only in the files | 1 component | Its name has 65 characters. Backstage refuses more than 63 |
| No `spec.definition` | 3 APIs | `$text` is a URL in another repository, which the connector does not fetch |
| More `ownerOf` relations | 2 groups | They own the three APIs above |

Source: [backstage/backstage](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f)
at the revision and with the locations of [the migration test](../../experiments/backstage-migration/README.md),
plus one service user. Both connectors were built from this change. The comparison is
[`compare-records.py`](../../experiments/backstage-migration/compare-records.py). It ignores `uid`, `etag`
and the annotations in which Backstage records where it read an entity.

The connector's unit test makes the same comparison, without tolerance for order in `spec`, on the
three catalogs of [backstage-federation](../../examples/backstage-federation/README.md), which
`@backstage/plugin-catalog-backend` 4.0.6 served.

The [guide](../../npm/site/src/content/docs/operators/catalog-files.md) was followed as written on a
three-repository catalog with PostgreSQL 16 and OpenFGA 1.22.1, with intervals of 15 seconds: the
token read both components, a request without one got 401, and an edited `lifecycle` arrived. The
author of the guide did this, so it is no evidence of how a new reader fares.

Not checked: GitHub reads of a real organization with this setting, and catalogs over a few hundred
entities.
