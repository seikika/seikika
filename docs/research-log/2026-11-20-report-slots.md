---
date: 2026-11-20
pr: 3
commit: efbeb2e838
---

# Report slots

**Context:** D93

`<seikika-report>` renders scorecards in a shadow tree. Slots `header`, `nav`, and `footer` project light-DOM children; the host markup is not concatenated into the report. `-o html` inlines the element and the JSON (`site/public/report/index.html`, 323113 bytes). `-o web --out DIR` also writes `seikika-report.js` (10551 bytes) and `report.json` (312132 bytes). A second run matches byte for byte. A `</script>` inside the JSON is escaped. This site's host is `site/src/pages/report-hosted.astro`. `maintainer-site`: all 8 pages gold, including the demo page that links to the host. `seikika test portal` 92/92. Ratchet matches `portal/results.json`; no regressions. Headless Chrome loaded the host (slots filled, the page title kept) and the one-file page (slots empty, the page title set to the portal), switched a scorecard tab, and filtered the entity list to empty and back. Not run: the published Pages URL
