---
date: 2026-12-02
pr: 306
commit: 52a1131d90
---

# JavaScript coverage is per package

`seikika test .seikika` failed four expectations that asked `maintainer-js-coverage` to score `package-json:` entities and `raise-js-line-coverage` to name those packages: `No such key: linePercent` and `no score maintainer-js-coverage for package-json:…`. The collector test failed the same way: `coverageRecords` returned one row per source file (`npm/report-ui/scripts/review-map.mjs`, `npm/report-ui/src/gap.mjs`, `scripts/check-coupling.mjs`, `scripts/github-emulate/connector.mjs`) instead of one row per owning `package.json`. After the map wrote `coverageTool`, `linePercent`, `uncoveredLines` and `uncoveredLineCount` onto `PackageJson`, the same `seikika test` run passed 182 expectations, including the campaign aggregate (3 packages in scope, 1 meeting, measure 3). [Decision](../decisions/D01M8T71FV7XFSARYGJJPGX4AHK.md)
