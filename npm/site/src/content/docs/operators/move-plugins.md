---
title: Move your own Backstage plugins
description: Decide what to build in Seikika for each kind of Backstage plugin your company wrote.
---

Seikika does not load Backstage plugins. There is no compatibility layer for `createPlugin`, `useEntity`, `useApi` or backend modules, and nothing converts a plugin for you. You rebuild what each plugin does on one of the parts below. For public plugins, first look for a [ready-made panel](https://seikika.com/next/operators/tool-panels/).

## Choose what to build

| Your plugin | Build | Code you write |
| --- | --- | --- |
| A card that shows what a tool with a JSON API knows | In the Next edition, a [panel over the HTTP connector](https://seikika.com/next/connectors/http/reference/) | None |
| A card with its own look, from data in the catalog | A [component for entity pages](/authors/portal-components/) | React, Vue, Svelte or plain TypeScript |
| A different arrangement of a kind's page | The kind's `display` in the manifest, or a component | None, or as above |
| A full page with its own address | Not supported. Run it as a separate web app that reads the [HTTP API](/users/api/), and link to it | Your app |
| A backend with its own API and database | A [surface](/operators/surfaces/#run-your-own-backend-as-a-surface), or a separate service | Any language |
| A card that needs that backend | A [component](/authors/portal-components/#read-from-your-own-backend) that asks the surface | React, Vue, Svelte or plain TypeScript |
| A custom scaffolder action or template form | An [action](/operators/actions/#replace-a-backstage-scaffolder-action-or-form) | A script or a CI workflow |
| An entity provider | A [connector](/authors/connectors/#replace-a-backstage-entity-provider) | Python, Node, Go, Rust or any other language |
| A processor | Usually a [mapping in the manifest](/authors/connectors/#replace-a-backstage-processor) | Usually none |
| A scheduled task | A connector with a `freshness` interval, if the task collects data. Seikika has no general scheduler | Depends on the task |

A panel sends `GET` requests only, so it cannot read a GraphQL API. A scorecard cannot use what a panel shows, because the portal asks the tool only when someone opens the page. To score a value, store it with a connector.

To show a card for some components only, use the panel's `kinds` and `select`, or return `false` from a component's `mount`. Seikika does not move the rows of your plugin's database. Keep that database and give its address to the surface.

## Order the work

1. List your plugins and how many people opened each one last month. Leave out the ones nobody misses.
2. Move the plugins that collect data first. Panels, components and scorecards can then use their records.
3. Keep Backstage running for a plugin that has no replacement. Seikika can [read its catalog](https://seikika.com/next/operators/migrate-from-backstage/) at the same time.
