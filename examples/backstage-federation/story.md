---
title: Hold three Backstage catalogs to one standard
description: Read the Backstage catalogs of a company and two it acquired into one portal, merge what they catalogued twice, and score every component alike.
tool: Backstage
fixtureReport: true
---

Acme needs to know who owns each component at the two companies it just acquired. Globex and Initech already have catalogs in Backstage. Can Acme check all three catalogs without moving anyone’s data to a new Backstage deployment?

The portal declares one Backstage connector entry per deployment. Acme comes first so its claims take precedence. The Backstage package maps all three catalogs to the same kinds.

For bronze, the `group-catalog` scorecard requires an owner for each Component. For silver, it also requires a system and a lifecycle other than `deprecated`.

## Find the components that miss the standard

Select **group-catalog** in the fixture scorecards. Three components reach silver and three stop at bronze. Two Acme components lack a system. Initech’s `tps-reports` also lacks a system and its lifecycle is deprecated, so it fails both silver rules.

Each ID tells you which deployment supplied the record, as in `component:globex/ledger`. Where did Globex’s `shared-ui` go? The reviewed `aliases` merge it into `component:acme/design-system`.

Initech’s stub for the identity API merges the same way. Look up `api:acme/identity` and you’ll find `tps-reports` among its consumers. Jun Park has the same email in two catalogs, so one user belongs to both payments teams.

## Verify the fixture

From a source checkout with the CLI built, run:

```sh
target/debug/seikika validate examples/backstage-federation
target/debug/seikika report examples/backstage-federation --fixtures --all
```

The report lists `group-catalog (bronze: 3, silver: 3)` and the rules each bronze component fails. The fixtures are what the connector read from three catalogs, served with responses captured from `@backstage/plugin-catalog-backend` 4.0.6. They need no Backstage.

## Read the catalogs live

With `cargo` and `jq` installed, run `scripts/backstage-acceptance.sh`. It starts three stand-in Backstages that serve the captured catalogs, reads them through the connector, and checks that the live scores equal the fixture’s and that the catalog holds exactly the 19 expected entities. Then it stops Globex: `seikika report` fails with `Backstage globex entity list: could not connect`, and `--skip globex` reports Acme and Initech alone. Success ends with `ok: 19 entities from three deployments; {"bronze":3,"silver":3}`.

To read your own deployments, set each entry’s `url`, token secret and `uiUrl`. The token needs only `catalog.entity.read`, such as a static Backstage external access token restricted to the catalog plugin. Without it Backstage answers with an empty catalog, which the connector refuses rather than removing every entity. The acceptance covers the stand-in and `seikika report`. A served portal keeps a failed deployment’s last snapshot instead of failing, which the script does not exercise. [Backstage connector guide](https://seikika.com/connectors/backstage/) · [Backstage package guide](https://seikika.com/packages/backstage/)
