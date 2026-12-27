---
id: D01M8X6TNQA34YD06YRCKPH2WYX
decided: 2026-12-03T06:00:00Z
---

# Report addresses: hash by default, paths where the host serves them

## Decision Outcome

A report route is the report's own address, such as `catalog/Crate` or `scorecards?role=meta`.
Where it sits in the URL depends on the host:

| Host | Routing | Address | Why |
|---|---|---|---|
| Offline `report.html`, Storybook, an embedded portal, any static host | `hash` (default) | `/report/#catalog/Crate` | One file works anywhere; the server never sees the route |
| A static site that serves a page per route, such as seikika.com on GitHub Pages | `path` | `/report/catalog/Crate/` | Readable, shareable addresses; no `#` in links readers copy |

In path mode, `@seikika/astro-report` (`routing: "path"`) builds a small shell page for every
address the report links to: its sections, each kind, entity, scorecard, rule, track, campaign,
comparison, assessment, rubric and action. The snapshot is written once, at `<path>/data.json`
with a content-hash query, and every shell reads it, so pages stay small. Ids keep `:` and `/` in
the path (`/report/entity/crate:seikika-cli/`). An id no static file can hold (a space, `%`, `?`,
`#`, or an encoded slash in a rule's scorecard segment) gets no page; links to it still open from
inside the report. Links inside the report open without reloading the page, and the back button
works through `popstate`. An older `#route` link opens at its path address, and an alias, such as
`/report-hosted/`, forwards to the report.

The report reads and writes addresses through one module, `npm/report-ui/src/lib/nav.ts`, so no
view builds a `#` link itself. The site's report uses path mode; every other host keeps hash mode.

## More Information

See [frontend](../design/frontend.md#current-architecture) and
[the package README](../../npm/report-ui/README.md).
