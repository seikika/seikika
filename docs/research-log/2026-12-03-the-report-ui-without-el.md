---
date: 2026-12-03
pr: 338
commit: f1487038fc
---

# The report UI without el()

Every report page in `npm/report-ui` is now a Vue component, and `el()`, `svg()`, `link()`, `ReportContent` and `buildView` are gone. The proof that nothing changed for a reader is DOM parity against main. A script loads each of the 152 Storybook stories in Chromium at 1280×800, on main's build and on the branch's, and serializes `#storybook-root`. Before comparing, it normalizes what carries no meaning:
- comments;
- empty `class` and `style`;
- class and style order;
- the animated `flex-grow` and `width` values;
- generated ids and the attributes that reference them;
- `value` on form controls and `selected` on options, which Vue writes as attributes and the builders set only as properties;
- whitespace-only text, after merging adjacent text nodes;
- attribute-less wrapper divs around a single element.

Every conversion ended at `0 of 152 differ`, and so did the final tree after the deletions.

First renders are not enough, so each page's handlers were also driven on both builds with Playwright: show-all and fold toggles, pickers, filters, jump buttons, details, keyboard toggles, track slots and the CEL catalog filter. After each step the DOM, the hash, the open `details`, the control values and the focused element were compared. Overview, tracks and campaigns gave 22 steps and 0 differences; compare 6; catalog 17 on real stories and 51 on temporary stories covering federated and paged data; entity and scorecards 272 steps. The one intended difference is focus: a scorecard's Level and Outcome filter buttons now keep focus after a click, where the rebuilt buttons dropped it to the body.

`vue-tsc`, `pnpm check`, `pnpm check:coupling`, `pnpm build` and `node scripts/probe.mjs storybook-static` (608 passed) pass.
