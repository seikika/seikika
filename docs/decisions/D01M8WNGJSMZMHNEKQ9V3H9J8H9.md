---
id: D01M8WNGJSMZMHNEKQ9V3H9J8H9
decided: 2026-12-03T10:00:00Z
---

# Keep the Seikika design language, with Ark UI as its headless primitives

## Decision Outcome

Seikika keeps its own design system, named Calibration, rather than adopting an off-the-shelf
component library's look. It changes three things.

1. **The brand is the palette.** The token files now carry the Calibration brand from the
   homepage: ink `#1e211e`, paper `#f5f2e9`, rule `#cbc7ba` and the vermilion checkpoint `#b93825`.
   Calibration blue (`#2a5885` light, `#93bfe8` dark) is the interactive color. The tokens also
   hold palette ramps, a type scale, weights, measure, space, radius, shadow, motion, layout, z-order,
   the medal colors and eight category hues. `build-tokens.mjs` renders the JSON into `@seikika/ui`
   `tokens.css`. The token check fails on a stale sheet, a hex value in a consumer stylesheet, a text
   color under 4.5:1 on any surface in either scheme, or a changed brand value. The docs theme
   (Starlight), the homepage, the portal and the report all read these tokens.
2. **Ark UI is the behavior layer.** `@seikika/ui` depends on `@ark-ui/vue` 5.40.1 (MIT), which
   pins the same Zag.js 1.49.0 as the cascade select. Dialogs (the side sheet), tree views (the
   scope tree) and tooltips use Ark parts, styled only by the kit's `components.css`. A new widget
   with focus, keyboard or open-and-close behavior uses the matching Ark part.
3. **The kit has the components the report needed and was missing:** Button, Badge, Callout,
   StatTile, EmptyState, SideSheet, ScopeTree, Tooltip, AppShell, BrandMark and a segmented control.
   Storybook documents them, with the brand, the foundations, voice, accessibility, personas and
   patterns, under "Design system".

## Decision Drivers

PrimeVue 5 is commercially licensed. Vuetify and Material bring their own visual language.
Tailwind-based kits fight a single-file offline report. Ark gives accessible behavior under MIT,
for Vue and also for React, Solid and Svelte, which suits the multi-framework extension contract.
It leaves every pixel to our tokens.

## More Information

This supersedes the single `#2f5d8a` accent and the "no Zag machine in the kit" clauses of
[the token decision](./D01M8TRQXY3Z6QWG3SY26BZPKKE.md). Medal colors move into the token files.
The cascade select stays on Zag directly ([D01M8TTFW0T8VQJPAX7NJAGEJG2](./D01M8TTFW0T8VQJPAX7NJAGEJG2.md)).
See [the design system](../design/design-system.md) and [frontend architecture](../design/frontend.md).
