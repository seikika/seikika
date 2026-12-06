# @seikika/design

The design tokens of Calibration, Seikika's design system. This package is about **the box**: the
look of Seikika's own portal, report and docs. Page components stay in `@seikika/ui`, the portal,
the report and the site. They read CSS variables and carry no palette of their own
([D01M8WNGJSMZMHNEKQ9V3H9J8H9](../../docs/decisions/D01M8WNGJSMZMHNEKQ9V3H9J8H9.md),
[design-system.md](../../docs/design/design-system.md)).

## Layers

| Layer | Where | What belongs |
| --- | --- | --- |
| Tokens | `tokens/seikika.tokens.json`, `tokens/seikika.dark.tokens.json`, `tokens/seikika.resolver.json` | Brand and semantic colors (light and dark), palette ramps, medals, categories, type, measure, space, radius, shadow, motion, layout, z-order, component aliases |
| Applied sheet | `@seikika/ui` `src/tokens.css`, between the generated markers | The same values as CSS variables, rendered by `scripts/build-tokens.mjs`. This file ships in the public package |
| Skin and aliases | `@seikika/ui` `src/components.css`, `src/theme.css` | Component classes (`.sk-*`) and the short names pages use (`--bg`, `--accent`, `--pass`) |
| Pages | `@seikika/ui` components, `npm/ui`, `npm/report-ui`, `npm/site` | Composition and copy. No hex values |

`seikika.tokens.json` is the light foundation, in the Design Tokens Community Group 2025.10 shape.
`seikika.resolver.json` selects the dark file for `colorScheme: dark` and zeroes motion for reduced
motion.

## Brand

| Role | Token | Light | Dark |
| --- | --- | --- | --- |
| Ink | `color.fg` | `#1e211e` | `#f2efe6` |
| Paper | `color.bg` | `#f5f2e9` | `#121412` |
| Checkpoint (vermilion) | `color.brand` | `#b93825` | `#ef775d` |
| Calibration blue | `color.accent` | `#2a5885` | `#93bfe8` |

Vermilion marks the brand and where you are. It is never a status. The mark is
`@seikika/ui/components/BrandMark.vue` (inline SVG, so the offline report needs no file) and the
files in `npm/site/public/brand/`. `--brand-mark` remains the rebrand hook for pages that draw the
mark as a background.

## Editing a token

```sh
node npm/design/scripts/build-tokens.mjs   # render tokens.css from the JSON
pnpm --filter @seikika/design check        # stale sheet, AA contrast in both schemes, brand values, no hex in consumers
```

The check fails if `tokens.css` is stale, a text color is under 4.5:1 on `bg`, `card` or `tint` in
either scheme, a brand value changes, or a consumer stylesheet (`theme.css`, `components.css`, the
docs theme, the homepage, the federation playground) hard-codes a hex.

## Adding a component

Follow the style guide's [Introduction](../report-ui/stories/guide/pages/Introduction.vue) page in
Storybook (Design system › Overview › Introduction): a token first if the decision is new, an Ark UI
part for any behavior, `.sk-` classes in `components.css`, and a style-guide page.
