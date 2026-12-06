---
date: 2026-12-03
pr: 337
commit: 280b5392fe
---

# Design system gap analysis and report shell

The design system review and the report shell ([design-system.md](../design/design-system.md),
[report-personas.md](../design/report-personas.md); D01M8WNGJSMZMHNEKQ9V3H9J8H9,
D01M8WNGJV4QYBRY621KEVSM8DA, D01M8WNGJWM5WFG1NWHH5SW32XS) were verified from this checkout.
Library versions and licences (PrimeVue 5.0.6, Vuetify 4.3.6, Element Plus 2.14.9, Naive UI
2.45.3, Nuxt UI 4.13.1, Reka UI 2.12.0, Ark UI 5.40.1) were read from the npm registry; Ark UI
5.40.1's manifest pins Zag.js 1.49.0, the version the cascade select already used. The comparison
with Atlassian, Carbon, Primer, Polaris, Spectrum and Material is secondary: it describes their
public documentation structure as commonly known and was not re-fetched here.

`node npm/design/scripts/check-tokens.mjs` computed WCAG contrast for every text token on every
surface in both schemes, and for each medal ink on its level pill. It found two failures, both
fixed before commit: the brand on its tint was 4.47:1, and the `none` medal ink on a light pill was
4.39:1 (axe found the same pill in two scorecard stories). The Storybook probe ran axe on all 152
stories at desktop and phone widths in light and dark (608 views) and passed after fixes to the
guide's scrollable tables, swatch labels and that pill. Its `team-ownership` contract picks a
three-level scope in the new tree, filters the explorer sheet by property, operator and value, and
checks Escape and a reload at both widths. It found a closed side sheet still painted because the
sheet's `display: flex` overrode `hidden`. `federation.mjs` and `smoke.mjs` (with OpenFGA and the
built docs) passed. Screenshots of the docs in both schemes showed the Calibration palette and
lockup in place of Starlight's default theme.

Limits: no persona was observed with real readers; the top-three needs in report-personas.md are a
design judgement checked by stories and probe contracts. In this container `cargo test --no-fail-fast` passed every
target except `seikika-api`'s `confine::a_confined_connector_cannot_read_a_sibling`, which fails as
root on unmodified `main`. An earlier run also failed two `actions::storage` lease tests; they
passed on their own and in the full rerun, so they read as timing-sensitive, not as this change. The ratchet ran with every pinned tool installed
(bats from npm, as its GitHub download returned 403 here).
