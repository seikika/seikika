---
id: D01M8TRQXY3Z6QWG3SY26BZPKKE
decided: 2026-12-02T07:10:00Z
---

# Design tokens live beside the page components

## Decision Outcome

`@seikika/design` holds the Design Tokens Community Group documents and the CSS variables that apply them. The light file is the kit's existing hex values, with one accent (`#2f5d8a`, and `#8fbbe6` where the theme was already dark). The dark context is the `prefers-color-scheme: dark` block that `@seikika/ui` already shipped for those same roles. `@seikika/ui` keeps the variable names pages use (`--bg`, `--accent`, `--pass`, and the rest) and aliases them onto the tokens.

The public site and the docs theme use that same accent. Homepage paper, ink, and the calibration illustration are not recolored. The logo is the CSS variable `--brand-mark`. Pages that show the mark use `.sk-mark` and do not embed a file path.

Zag.js stays the behavior choice for a dialog, menu, or listbox. The portal, the report, and the site do not have one of those widgets, so the kit does not take the dependency. A later component that needs a focus trap adds the machine in `@seikika/design`. Page composition stays in `@seikika/ui` and the apps.

Medal colors remain in the `@seikika/ui` theme until a token file includes them. They were not part of the light token set this decision adopts.

## More Information

See [frontend architecture](../design/frontend.md) and [@seikika/design](../../npm/design/README.md).
