---
date: 2026-12-25
---

# Moving a public Backstage catalog and timing a new portal

**Migration.** With the released Seikika 0.17.0, a fresh agent moved the catalog of
[backstage/backstage](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f)
from a Backstage 1.58.0 app with only the
[migration guide](../../npm/site/src/content/docs/operators/migrate-from-backstage.md). 299 entities
arrived as 298. An earlier reader could not finish with the guide alone, and its findings changed the
guide. [Method, counts and limits](../../experiments/backstage-migration/README.md)

**Setup.** Ten fresh agents set up a portal over 48 entities, five per product. Time was
inconclusive. Seikika lost on tokens and tool calls. [Results](../../experiments/setup-ab/RESULTS.md) ·
[adjudication](../../experiments/setup-ab/ADJUDICATION.md)

**Checked by hand on 0.17.0:**

- A portal started while Backstage was down stayed empty after Backstage returned, with `freshness`
  at 10 seconds and `/readyz` reporting ready. A restart filled it. `freshness_request` in
  `crates/seikika-connect-core/src/hub.rs` returns nothing until a kind has been read once.
- `relations.ownedBy` finds nothing for an owner group that is not in the catalog. Backstage finds
  the entities. Sending `spec.owner` as a second `filter` gives 64 of 64 on the portal.
- An uppercase `email` claim is refused in `oidc` mode with `identity-unmapped`, and group claims are
  ignored.
