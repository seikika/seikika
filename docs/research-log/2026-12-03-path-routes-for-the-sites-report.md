---
date: 2026-12-03
pr: 340
commit: fd055e6f56
---

# Path routes for the site's report

D01M8X6TNQA34YD06YRCKPH2WYX was verified from this checkout. `seikikaReport({ routing: "path" })`
builds a shell page per report address and one `data.json`. With the S4S snapshot from
`seikika report .seikika --tree --skip runner,github-actions --baseline .seikika/results.json -o web`
(7,949,965 bytes, 60 scorecards), the site build wrote 4,381 report pages of about 1.5 KB each.
That is 14,758,521 bytes under `dist/report/`, including the snapshot once. Before, the snapshot
was inlined in `/report/` and again in `/report-hosted/`. No route was skipped as unservable. The
`s4s` fixture gives 2,035 pages. `node --test npm/report-ui/scripts/report-paths.test.mjs` checks
four fixtures. Every route has a page whose URL is what `hrefTo` writes in path mode, and
`routeOfUrl` reads it back as the same route. `smoke.mjs` against that build checks the
following. A rail tab and a kind link change the path without reloading the page. Back returns.
The snapshot is requested once per visit. `/report/entity/<id>/` opens directly.
`/report/#catalog/<kind>` and `/report-hosted/#catalog/<kind>` land on `/report/catalog/<kind>/`.
The hash-mode offline bundle (`pnpm --filter @seikika/astro-report build`) and the hosted portal
smoke steps were unchanged and passed.

Limits: GitHub Pages' decoding of `%2F` was not tested, so a rule whose scorecard name contains a
slash gets no page. The current snapshots have none. Public docs still link to `/report/#…`. The
site connector's `links-resolve` resolves a root-relative link only to a content page, a public
file or a route in `site-routes.json`. A path-form report link would read as missing, while the
hash form forwards. The sitemap now lists every report page.
