---
date: 2026-12-06
---

# Backstage connector and package over three captured catalog-backend 4.0.6 catalogs


**Result: the `backstage` connector reads the three catalogs a real `@backstage/plugin-catalog-backend`
4.0.6 served, and the `backstage` package merges them into the expected 19 entities.** A live read
through three stand-in Backstages scores exactly as the committed fixtures, and an outage of one
deployment fails the report naming it. Design: [backstage-compatibility.md](../design/backstage-compatibility.md) §4.5.

## What was checked

| Check | Command | Result |
|---|---|---|
| Connector against the stand-in (paging, cursor without filters, errors as 4.0.6 sends them, token never echoed, conformance kit) | `cargo test -p seikika-connector-backstage` | 8 unit and 20 integration tests pass; conformance 23/23 |
| Package over the connector's real output for the three catalogs | `seikika test packages/backstage/tests` | 8/8 assertions |
| Live read, fixtures, entity set, outage, token | `scripts/backstage-acceptance.sh` | `ok: 19 entities from three deployments; {"bronze":3,"silver":3}` |
| Wildcard map rules and diagnostics | `cargo test -p seikika-model -p seikika-derive` | Pass, including four new cases in `crates/seikika-model/tests/failing/` |

## Inputs

- `examples/backstage-federation/backstage/{acme,globex,initech}.json`: the `GET
  /api/catalog/entities/by-query?limit=500` answers of catalog-backend 4.0.6 for the catalogs in
  `experiments/backstage-compat/backstage/catalogs/`, captured in the first entry of this topic
  ([2026-12-06](2026-12-06-radical-compatibility-with-backstage-federation-as-connectors-a.md)),
  with local file paths replaced by `/srv/catalog/<name>.yaml`.
- `crates/seikika-connector-backstage/tests/fixtures/backstage-4.0.6-errors.json`: the error
  bodies the same backend returned for an unknown entity, a missing token and the last page.
- The fixtures in `packages/backstage/tests/fixtures/` and `examples/backstage-federation/fixtures/`
  are `seikika connector drive` output of the connector against the stand-in serving those files.

## Found in review

An independent review read the catalog-backend 4.0.6 source and changed four behaviours:

| Finding | Evidence | Change |
|---|---|---|
| A token denied `catalog.entity.read` gets HTTP 200 with `{"items":[]}`, and `by-name` gets 404 `NotFoundError` | `AuthorizedEntitiesCatalog.queryEntities` returns an empty result when the decision is DENY; reproduced against a scratch server | A resync that lists no entities and no users fails unless `allowEmpty` is set. A refresh lists one entity before its first `not_found`, and if it sees none the ids are errors. The token's need for `catalog.entity.read` is documented |
| An empty page with a `nextCursor` ended the read and closed the snapshots | 4.0.6 reads `limit + 1` rows before it gives a cursor, so only something between sends this | It fails the read |
| A token ending in a newline, as a secret file often does, failed as `could not connect` | reqwest refuses the header and sends nothing | The token is trimmed, and a token a header cannot carry stops the connector at start |
| A user with `email: ""` got its slug as `email` | Scratch assertion on the package | The rule compares `login` with `slug`; `initech/ghost` in the package fixtures pins it |

The stand-in is stricter than 4.0.6 in one place: 4.0.6 ignores filters sent with a cursor, and
the stand-in refuses them, so the tests fail if the connector sends both.

## Limits

- No live Backstage was reachable from the session at this step; the stand-in reproduces the
  recorded 4.0.6 bodies and its paging. `BACKSTAGE_URL` and `BACKSTAGE_TOKEN` run the conformance
  kit against a real one.
- A permission policy that hides some kinds but not users passes both checks, and those kinds
  read as empty. The connector README says to grant `catalog.entity.read` for every kind read.
- A served portal keeping a failed deployment's last snapshot is not exercised; the acceptance
  covers `seikika report`, which fails on a failed connector by design.
- One CI run failed in an unrelated OpenFGA test with a 503 that passed 3/3 locally (friction
  #450).
