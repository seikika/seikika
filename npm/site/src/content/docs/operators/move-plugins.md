---
title: Move your own Backstage plugins
description: Decide what to build in Seikika for each kind of Backstage plugin your company wrote.
---

Seikika does not load Backstage plugins. There is no compatibility layer for `createPlugin`, `useEntity`, `useApi` or backend modules, and nothing converts a plugin for you. You rebuild what each plugin does on one of the parts below. For public plugins, first look for a [ready-made panel](/operators/tool-panels/).

## Choose what to build

| Your plugin | Build | Code you write |
| --- | --- | --- |
| A card that shows what a tool with a JSON API knows | A [panel over the HTTP connector](/connectors/http/reference/) | None |
| A card with its own look, from data in the catalog | A [component for entity pages](/authors/portal-components/) | React, Vue, Svelte or plain TypeScript |
| A different arrangement of a kind's page | The kind's `display` in the manifest, or a component | None, or as above |
| A page about one team | A component on the `Group` page. The home page links people to their teams | React, Vue, Svelte or plain TypeScript |
| A full page with its own address | In the Next edition, a [page of your own](/authors/portal-components/#add-a-page). In release 0.23 and earlier, a separate web app that reads the [HTTP API](/users/api/), with a link to it | JavaScript, with a framework or without |
| A backend with its own API and database | A [surface](/operators/surfaces/#run-your-own-backend-as-a-surface), or a separate service | Any language |
| A card that needs that backend | A [component](/authors/portal-components/#read-from-your-own-backend) that asks the surface | React, Vue, Svelte or plain TypeScript |
| A custom scaffolder action or template form | An [action](/operators/actions/#replace-a-backstage-scaffolder-action-or-form) | A script or a CI workflow |
| An entity provider | A [connector](/authors/connectors/#replace-a-backstage-entity-provider) | None if the tool has a JSON API that answers `GET`: use the [HTTP connector](/connectors/http/reference/). Otherwise any language |
| A processor | Usually a [mapping in the manifest](/authors/connectors/#replace-a-backstage-processor) | Usually none |
| A scheduled task | A connector with a `freshness` interval, if the task collects data. Seikika has no general scheduler | Depends on the task |

A panel sends `GET` requests only, so it cannot read a GraphQL API. A scorecard cannot use what a panel shows, because the portal asks the tool only when someone opens the page. To score a value, store it with a connector, as [below](#score-what-your-backend-stores).

To show a card for some components only, use the panel's `kinds` and `select`, or return `false` from a component's `mount`. When only your backend knows, call `hide()` after it answered. Seikika does not move the rows of your plugin's database. Keep that database and give its address to the surface.

## Score what your backend stores

A program of yours can print the latest value of each component as a record, such as `{"type":"record","kind":"coverage","externalId":"coverage:web","data":{"entity":"component:default/web","line":82.5}}`. The `runner` connector starts it on a schedule, a field keeps the value, and a scorecard reads the field:

```yaml
connectors:
  - name: coverage
    package: builtin:runner
    runtime: in-image
    records: [coverage]
    freshness: {coverage: 15m}
    config:
      jobs:
        - {name: latest, kinds: [coverage], command: [/srv/portal/latest-coverage.mjs]}

kindExtensions:
  - kind: Component
    namespace: coverage
    owner: group:default/platform
    fields:
      line: {type: number}
    map:
      - from: coverage/coverage
        id: record.entity
        set: "{'line': record.line}"

scorecards:
  - name: tested
    kind: Component
    owner: group:default/platform
    levels: [covered]
    rules:
      - name: lines
        level: covered
        check: entity.coverage.line >= 70
        fix: Add tests until they reach 70% of the lines.
```

## Order the work

1. List your plugins and how many people opened each one last month. Leave out the ones nobody misses.
2. Move the plugins that collect data first. Panels, components and scorecards can then use their records.
3. Keep Backstage running for a plugin that has no replacement. Seikika can [read its catalog](/operators/migrate-from-backstage/) at the same time.
