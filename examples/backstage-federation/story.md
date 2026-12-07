---
title: Hold three Backstage catalogs to one standard
description: Read the Backstage catalogs of a company and two it acquired into one portal, merge what they catalogued twice, and score every component alike.
tool: Backstage
fixtureReport: true
---

Acme runs Backstage. It acquired Globex and Initech, which run their own. A platform engineer at Acme now answers for every component in all three catalogs, and wants one standard for them without migrating anyone’s Backstage. The portal declares one entry of the Backstage connector per deployment, Acme first so that its claims win, and includes the Backstage package to map the catalogs into one set of kinds. The `group-catalog` scorecard asks every Component for an owner at bronze, and for a system and a lifecycle other than `deprecated` at silver.

## Find the components that miss the standard

Open the fixture scorecards and select **group-catalog**. Three components reach silver and three stop at bronze. Each ID names the deployment that catalogued it, such as `component:globex/ledger`. Initech’s `tps-reports` fails both silver rules: it has no system and its lifecycle is deprecated. Two Acme components have no system. Globex’s `shared-ui` is not listed, because the reviewed `aliases` merge it into `component:acme/design-system`. Initech’s stub of Acme’s identity API merges the same way, so `api:acme/identity` lists `tps-reports` as a consumer. Jun Park has one email in two catalogs and is one user, a member of both payments teams.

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
