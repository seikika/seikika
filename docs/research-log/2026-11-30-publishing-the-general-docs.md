---
date: 2026-11-30
pr: 235
commit: 7067321410
---

# Publishing the general docs

Reviewed the 63 public content pages outside the two marketplaces from source revision `0c679d18`. The [inventory audit](../audits/general-docs-publishing.md) records the reader’s decision and disposition for each page and summarizes primary guidance from Dunford, Diátaxis, React, Google and W3C. Three GitHub source links still pointed outside the current npm workspace. The public capability summary called the static federation index proposed while the organization snapshot already let readers inspect composed child reports.

On Linux, with a source-built CLI, ran the quickstart with `init --yes` in a disposable checkout. Moving `portal.md` produced exit 1 with `links-resolve: + portal.md` for `doc:README.md`. Restoring it produced exit 0 against the original baseline. Validated and tested the repo starter, reference portal, Shell, SARIF and OpenSSF Scorecard fixtures. Confirmed that the passed ownership expectations distinguish Ledger’s unverified claim from checkout-web’s bronze level.

Built the site and Storybook, followed both home page links by keyboard, decoded the portal fixture screenshot, and opened the demo’s **Public docs pages** scorecard. All 63 general pages fit 320, 390 and 1440 CSS pixels in Chromium and reached gold on the structural site scorecard. The published UI smoke test now checks narrow layout, local destinations, static section fragments and current-branch source paths on the general docs. The [marketplace checks](../../npm/report-ui/scripts/smoke.mjs) also passed. These checks establish behavior in the fixtures and rendered site. Independent reader comprehension and outcomes of the proposed competitor pilots remain unmeasured.
