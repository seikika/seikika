---
date: 2026-12-02
pr: 327
commit: 3997af9fc0
---

# Cascade select for catalog property filters

`@zag-js/cascade-select` 1.49.0 and `@zag-js/vue` 1.49.0. The machine marks each item `role="treeitem"` and sets `aria-expanded`, `aria-haspopup="menu"`, and `aria-level="0"` on the root column. Axe rejects that level and rejects `aria-expanded` on `role="option"`. An open list with no highlight sets `aria-activedescendant` to `…:item:`, which is not an option. Seikika keeps `role="option"` inside the listbox, drops those tree attributes, and omits the active descendant until a row is highlighted. An empty collection is a status, not a listbox. Declaring `--cascade-*` on `:root` as `var(--color-*)` computed the light hex there, so dark mode kept `#5f5f5a` on `#141413` and failed contrast. The aliases are declared on `.seikika-ui`, beside the dark semantic overrides.

`pnpm --filter @seikika/ui check`, `pnpm --filter @seikika/astro-report check`, and `pnpm --filter @seikika/design check` passed. Playwright Chromium 159.0.8154.6 ran `node scripts/probe.mjs storybook-static --filter cascade-select` (28 passed) and `--filter team-ownership` (4 passed). [Decision](../decisions/D01M8TTFW0T8VQJPAX7NJAGEJG2.md)
