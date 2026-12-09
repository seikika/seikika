---
date: 2026-12-08
---

# Stable and Next documentation from one checkout

The live GitHub release inventory showed the Backstage connector, surface, and package first together at `v0.7.0`. At `v0.8.0`, it showed no published Port connector, surface, or package. Both documentation builds use the same Markdown and MDX. Stable checks each article and section against the release inventory, and Next keeps its own search. [Release procedure](../RELEASING.md#publish-stable-and-next-documentation)

- `pnpm docs:build` installed the published `0.8.0` CLI, three starter connectors, and two Backstage binaries in a fresh mise directory on Linux x86-64. The Stable build generated its CLI and MCP references from the installed CLI.
- `node npm/report-ui/scripts/smoke.mjs` passed the connector and package journeys, channel-scoped search, separate navigation, and the direct Stable Port routes returning 404. It checked links and 320-pixel layouts on 80 general documentation pages.
- `node npm/report-ui/scripts/docs-simulators.mjs` passed. `node --test --test-isolation=none npm/site/scripts/docs-release-inventory.test.mjs` checked incomplete archives, release ordering, missing checksums, and Port promotion across a single release.
- A disposable Stable Astro build pointed at a synthetic complete Port release. With the same documentation sources, it generated the Port connector and package routes, a package include pin, and a sitemap containing Port. The synthetic inventory was used only in the scratch build.

The hosted report includes generated routes with directory names ending in `.html`. The Next staging test covers those directories and verifies that links to Stable-only content keep their original URLs. The report itself is published once at its existing route.

Pages regenerates its inventory from GitHub release metadata and tagged trees. The release workflow dispatches Pages after the released binaries pass the mise consumer checks. Local rehearsals exercised the documentation and fixture paths. The link from a future release run to a hosted Pages deployment is tested when the repository next publishes a release.
