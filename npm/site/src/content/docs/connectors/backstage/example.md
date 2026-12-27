---
title: Worked example — Score three companies’ components against one standard
description: "A platform engineer reads three Backstage catalogs into one portal and finds the components that miss the group’s standard."
sidebar:
  label: Worked example
  order: 3
---

Acme runs Backstage and has acquired Globex and Initech, which run their own. A platform engineer at Acme now answers for every component in all three catalogs. Which components lack an owner, a system or a live lifecycle, whichever Backstage catalogued them?

## What the operator connects

The operator declares one `backstage` connector entry per deployment, Acme first so that its claims win, and gives each the backend URL and a read-only catalog token. The [Backstage package](/packages/backstage/) maps every entry into catalog kinds. Its `aliases` list the two components that the acquired companies catalogued under their own names. The `group-catalog` scorecard checks every Component for an owner at bronze, and for a system and a lifecycle other than `deprecated` at silver. [Configuration reference](/connectors/backstage/reference/) · [Example manifest](https://github.com/seikika/seikika/blob/main/examples/backstage-federation/seikika.yaml)

## Read the result

From the Seikika source checkout, replay the fixture. It holds the records the connector read from three catalogs, served by a stand-in that answers with responses captured from `@backstage/plugin-catalog-backend` 4.0.6. It needs no Backstage.

```sh
seikika report examples/backstage-federation --fixtures --all
```

The text report lists each component with its level and the rules it fails:

```text
## group-catalog  (bronze: 3, silver: 3)

- **bronze** `component:acme/design-system`: in-a-system
- **bronze** `component:acme/identity-service`: in-a-system
- **silver** `component:acme/payments`
- **silver** `component:globex/ledger`
- **silver** `component:globex/payments`
- **bronze** `component:initech/tps-reports`: in-a-system, not-deprecated
```

Each ID starts with the deployment that catalogued the component. Globex’s `shared-ui` does not appear, because the alias merged it into `component:acme/design-system`. For the HTML report, run `seikika report examples/backstage-federation --fixtures -o html --out backstage-report.html`, open the file, choose **tps-reports** under Component, and open **group-catalog**. It passes **Owned** and fails **In a system** and **Not deprecated**.

![The tps-reports component's group-catalog scorecard in the Seikika fixture report: bronze, with In a system and Not deprecated failing and Owned passing](/connectors/screens/backstage.png)

The next action belongs to Initech’s team: set `spec.system` in the component’s `catalog-info.yaml` and retire the component or change its lifecycle. Its owner, `group:initech/tps`, is listed under **Every field**, with a link to the entity’s page in Initech’s Backstage.

## Read three Backstages live

The acceptance script starts three copies of the connector tests’ stand-in Backstage, one per company, and reads them through the connector. It also runs the conformance kit and stops Globex to show an outage. Build the workspace first with `cargo build`. It needs bash 4, `curl`, `jq` and `python3`.

```sh
scripts/backstage-acceptance.sh
```

Success ends with this line:

```text
ok: 19 entities from three deployments; {"bronze":3,"silver":3}
```

The script checks that the live read scores the same as the fixture and holds exactly the 19 expected entities, so the aliased duplicates merged. With Globex stopped, `seikika report` fails with `Backstage globex entity list: could not connect`, and the same report with `--skip globex` lists Acme’s and Initech’s entities alone. To read your own deployments, set each entry’s `url`, token secret and `uiUrl`. The script covers `seikika report` and one read of a served portal through Backstage's Catalog API. It does not show how a served portal keeps the last snapshot of a deployment that is down.

[Acceptance script](https://github.com/seikika/seikika/blob/main/scripts/backstage-acceptance.sh) · [Connector overview](/connectors/backstage/)
