# Design system: Calibration, gap analysis and recommendation

*Status:* current. Decided in [D01M8WNGJSMZMHNEKQ9V3H9J8H9](../decisions/D01M8WNGJSMZMHNEKQ9V3H9J8H9.md)
(keep our design language, with Ark UI underneath), [D01M8WNGJV4QYBRY621KEVSM8DA](../decisions/D01M8WNGJV4QYBRY621KEVSM8DA.md)
(the report shell) and [D01M8WNGJWM5WFG1NWHH5SW32XS](../decisions/D01M8WNGJWM5WFG1NWHH5SW32XS.md)
(filter operators). This document is about **the box**: how Seikika's own UIs look and behave. It
does not change any tool in the box.

## Conclusion

**Keep our own design system. Put Ark UI underneath it. Rewrite the report's imperative views
into Vue components page by page, not in one pass.**

- Our design *language* (the Calibration brand, the medal and level vocabulary, the evidence-first
  data displays) is the product. No library has medals, level bars, hatched "not assessed" segments,
  role marks or tally rings. We would rebuild them on any library.
- What we lacked was *behavior* (dialogs, trees, tooltips, menus with correct focus and keyboard
  handling), *breadth* (basic components such as buttons, callouts and stat tiles), and
  *documentation*. Ark UI supplies the behavior under MIT, on the Zag.js version we already pin.
  We built the breadth and the documentation.
- The weak point was the report's 5,000 lines of imperative `el()` DOM builders, which the Vue shell
  wrapped and edited by DOM surgery. That made polish slow and inconsistent, whatever library we chose,
  so it was a migration, not a reason to switch. Every report page is now a Vue component, with the
  same markup the builders produced (see the [research log](../research-log/2026-12-03-the-report-ui-without-el.md)).

## 1. What we had before this change

| Area | State | Gap |
|---|---|---|
| Tokens | 11 colors, 3 type sizes, 5 spaces, 1 radius, 1 motion in DTCG files; one blue accent | No brand color in any token; medals outside the token files; no scale for type, space, radius, elevation or layout |
| Brand | Homepage used the Calibration palette and mark; nothing else did | Docs ran Starlight's default theme; the report showed no logo and no brand color |
| Components | Page frames, LevelBadge, RoleMark, DataValue, DataGrid (TanStack), CascadeSelect (Zag) | No button, badge, callout, empty state, dialog, sheet, tree, tooltip, stat tile or shell |
| Storybook | "Design system/Kit": colors, type, motion, errors, logo, roles, adding a component | No principles, foundations depth, contrast evidence, component props, usage rules, patterns or personas |
| Report UI | Vue shell around imperative views; scope select and federation explorer at the top of every page; long lines across the screen | See the problem list (§5) |

## 2. How public design systems document themselves

The public documentation of Atlassian Design System, IBM Carbon, GitHub Primer, Shopify Polaris,
Adobe Spectrum and Google Material 3 share one structure. *Secondary: from the structure of their
public sites as commonly known; not re-fetched in this session, and Meta's internal systems are not
public, so they were not compared.*

| Section | What the mature systems have | Seikika before | Seikika now |
|---|---|---|---|
| Overview | Principles, how to use, contribution | One page on adding a component | Introduction with principles, layers, contents and contribution order |
| Brand | Logo construction, clear space, minimum size, misuse, lockups | Mark and a rebrand preview | Logo and mark, tones, lockups, clear space, sizes, misuse, files; brand in use across surfaces |
| Color | Palette ramps, semantic roles, light and dark, contrast evidence | 11 swatches and a hex list | Palette ramps, semantic roles per scheme, computed contrast table, medals, categories, rules |
| Typography | Scale, weights, line height, measure, numerals | 5 lines of samples | Eight-step scale, weights, measure with a do and a don't, numerals and code |
| Layout | Spacing scale, grid, breakpoints, shell | None | Spacing scale, shell anatomy, breakpoints, layout tokens |
| Shape and elevation | Radius, shadows, layering | None | Radius, elevation, z-order |
| Motion | Durations, easing, reduced motion | One sample | Tokens, live comparison, rules |
| Iconography | Icon set and rules | None | The glyph inventory and its meanings |
| Data visualization | Chart forms, palettes, honesty rules | Atoms on a "Components" page | Levels, progress, comparison, categories, honesty rules |
| Content | Voice, tone, vocabulary | None | Rules, a vocabulary table, examples |
| Accessibility | Commitments and how they are tested | None | Commitments and the commands that test them |
| Components | One page each: purpose, variants, do and don't, props | Cascade select and data grid stories | Actions, badges and marks, feedback, stat tiles, overlays, navigation, fields, plus the cascade select, data grid and score atoms |
| Patterns | Empty states, errors, filtering, navigation | None | Standards vs meta-standards, collections, filtering, empty/loading/error, exploring a federation |
| Personas | Usually in research, sometimes in the system | None | Personas page with each persona's top needs and where the report meets them |

## 3. Libraries considered

Checked against the npm registry in this session (versions and licences as published there):

| Library | Version | Licence | Fit |
|---|---|---|---|
| PrimeVue | 5.0.6 | PrimeUI licence; a key is needed above a revenue and team-size threshold | Ruled out: Seikika is MIT and must stay usable by any organization |
| Vuetify | 4.3.6 | MIT | Material look by default; theming fights our brand; heavy for a single-file report |
| Element Plus | 2.14.9 | MIT | Admin-console look; same theming cost |
| Naive UI | 2.45.3 | MIT | CSS-in-JS theming; weaker fit for static CSS tokens |
| Nuxt UI | 4.13.1 | MIT | Tailwind; ties the report's styling to a Tailwind build |
| Reka UI | 2.12.0 | MIT | Headless and good; Vue only |
| **Ark UI** | **5.40.1** | **MIT** | **Headless, built on Zag.js 1.49.0 (the version we pin), and also ships React, Solid and Svelte with the same API** |

Headless wins because the brand and the domain components are the value, and because the
catalog UI extension contract supports React, Svelte and Vue bundles: one behavior library across
those frameworks keeps extensions consistent.

## 4. What changed

| Layer | Change |
|---|---|
| Tokens (`npm/design`) | Brand palette, ramps, type scale, weights, tracking, measure, space 1–10, radius, shadow, motion, layout, z-order, medals and categories, light and dark. `build-tokens.mjs` renders `tokens.css`; `check-tokens.mjs` checks freshness, AA contrast in both schemes, brand values and that no consumer stylesheet hard-codes a hex |
| Kit (`npm/ui-kit`) | `components.css` skin; Button, Badge, Callout, StatTile, EmptyState, SideSheet (Ark dialog), ScopeTree (Ark tree view), Tooltip (Ark), AppShell, BrandMark, a segmented control; prose measure and branded headings in `theme.css`; quiet defaults for bare fields; DataGrid header polish |
| Docs (`npm/site`) | Starlight mapped onto the palette in both schemes; lockup logo; heavy headings; vermilion checkpoint on the current page and table of contents; homepage on tokens |
| Report (`npm/report-ui`) | The shell, the scope tree, the explorer sheet, the standards and meta-standards split, group standings, filter operators, measure (D01M8WNGJV4QYBRY621KEVSM8DA, D01M8WNGJWM5WFG1NWHH5SW32XS) |
| Storybook | "Design system" with Overview, Brand, Foundations, Components and Patterns (25 pages), reading values from the token JSON |
| Collections and the meta side | `CollectionView` and `ViewSwitch` in the kit: every list (kinds, tracks, campaigns, scorecards, rubrics) has a search, its filters, and cards or a grid, with `?view=grid` in the address. The rail has a Standards group and a Meta-standards group with the same collections, plus a Health page for the meta side; meta kinds move to a meta-catalog, so each entity has one home. The `.sk-meta-surface` class, a double line on the tint, marks anything about the standards themselves; `--color-meta` and `--color-meta-bg` name the muted ink and the tint for that use, deliberately not a hue ([report-ux §7](./report-ux.md#7-standards-and-meta-standards)). Hosts that serve it, such as seikika.com, use path routes instead of hashes (D01M8X6TNQA34YD06YRCKPH2WYX) |

## 5. Prioritized problems from a fresh assessment

The assessment walked the report and portal stories at 1440px, 390px and in dark mode, against
the three personas in [report-personas.md](./report-personas.md). Fixed in this change:

| # | Problem | Fix |
|---|---|---|
| 1 | No brand in the report or docs | Tokens, docs theme, brand bar with the mark |
| 2 | Scope was a flat select with no hierarchy | Scope tree with counts in the rail |
| 3 | Federation explorer pushed every page's content down | Side sheet |
| 4 | Meta-standards separated only by a badge | Separate rail entries, index and overview panel |
| 5 | Paragraphs ran the width of the screen | 68-character measure |
| 6 | Filters only matched one value | Operators by field type |
| 7 | A closed side sheet stayed visible (`display:flex` overrode `hidden`) | `[hidden]` rule; found by the probe contract |
| 8 | Owners could not compare their group with others | "How groups compare" |
| 9 | Brand surface tint failed AA (4.47:1) | Lightened; the check now covers it |
| 10 | The views were imperative `el()` builders, so each fix was DOM surgery and the look drifted | Every page and atom is a Vue component in `npm/report-ui/src/views/` and `src/components/`; `el()`, `ReportContent` and `buildView` are gone |
| 11 | Each list had its own layout: the tracks were cards only, campaigns had a picker and a catalog list, and the kinds were tiles | One `CollectionView` with cards and a grid for every list |
| 12 | Kinds with no entities took a full tile each | Rated kinds first, unscored ones quieter, empty kinds folded into one sentence |
| 13 | Meta tracks, campaigns, rubrics and assessments mixed with the work's, and meta kinds had two homes | A Meta-standards rail group with the same collections, a Health page and a meta-catalog; each entity has one list |
| 14 | Campaigns had two homes (`catalog/Campaign` and `campaigns`) | One campaigns page; the old address redirects there |

Open, in priority order:

| # | Problem | Persona | Direction |
|---|---|---|---|
| 1 | The explorer mixes native selects with the cascade, and "Group by" is a select | Owner | Group-by as an Ark menu with search; kind as a chip filter |
| 2 | No change over time on the overview: a CTO cannot see whether things are improving | CTO | A sparkline of pass rate and top-level share across snapshots, where the publication history exists |
| 3 | Empty states in the views are bare sentences ("No scorecard results to display") | All | Use `EmptyState` with the next step |
| 4 | Under 1100px the rail is a scrolling row that hides its groups | Owner | A "Views" sheet on narrow screens, like the scope sheet |
| 5 | Data grid column tools (reorder, resize) show only on hover | Owner | A column menu (Ark menu) with the same actions, reachable by keyboard |
| 6 | The overview hero's level columns crowd between 1100px and 1300px | CTO | Stack the columns under the hero below 1300px |

## Sources

- npm registry metadata for `primevue`, `@ark-ui/vue`, `reka-ui`, `@nuxt/ui`, `naive-ui`,
  `vuetify`, `element-plus` (versions and `license` fields), read in this session.
- PrimeVue licence terms: the PrimeUI licence published with PrimeVue 5 (primary, read in this session).
- Ark UI and Zag.js package manifests in `node_modules` (dependency pins).
- WCAG 2.2 contrast formula, as implemented in `npm/design/scripts/check-tokens.mjs`.
- [Homepage brand](./homepage-brand.md), [report UX](./report-ux.md), [frontend](./frontend.md).
