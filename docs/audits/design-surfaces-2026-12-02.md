# Design surfaces, 2026-12-02

Short pointer. The gap list is the design-surface audit kept with the design-system research. This file records what the kit change did.

`@seikika/design` now holds the DTCG light tokens, the dark context taken from `theme.css`, and the CSS variables. `@seikika/ui` aliases `--bg`, `--accent`, `--pass`, and the other existing names onto them (D01M8TRQXY3Z6QWG3SY26BZPKKE). The site chrome uses that accent. Storybook's Design system/Kit stories print the hex values in the story source.

Still open: medal colors stay in `theme.css`, the mark SVG still paints its checkpoint, and there is no dialog, menu, or listbox, so Zag.js is not a dependency yet. The report already disables transitions under `prefers-reduced-motion`.
