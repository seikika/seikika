# @seikika/design

Tokens and the brand mark for Seikika. Page components stay in `@seikika/ui`, the portal, the report, and the site. They read CSS variables. They do not carry their own palette.

This package stores the token documents. The CSS sheet that applies them ships in `@seikika/ui`. It is not a component factory. The cascade select is the first Zag.js machine, and it ships in `@seikika/ui` because the public package cannot depend on this private one.

## Layers

| Layer | Where | What belongs |
| --- | --- | --- |
| Tokens | `tokens/seikika.tokens.json`, `tokens/seikika.dark.tokens.json`, `tokens/seikika.resolver.json` | Color, type, space, radius, motion, and the logo URL |
| Applied sheet | `@seikika/ui` `src/tokens.css`, exported as `@seikika/ui/tokens.css` | The same values as CSS variables. This file ships in the public package |
| Aliases | `@seikika/ui` `src/theme.css` | The names pages already use (`--bg`, `--accent`, `--pass`) pointed at the tokens |
| Pages | `@seikika/ui` page components, `npm/ui`, `npm/report-ui`, `npm/site` | Composition and copy. No new raw accent |

`seikika.tokens.json` is the light foundation, in the Design Tokens Community Group 2025.10 shape. `seikika.resolver.json` is the resolver document: `colorScheme` selects the dark file, and `motion` sets the fast duration to 0ms when the reader prefers reduced motion. The dark hex values are the ones `theme.css` already used. The palette is not a new set of hues.

## Logo

`--brand-mark` is the mark. The default is `/brand/mark.svg`. A rebrand edits that variable. Pages use `.sk-mark` and do not embed a path. `--brand-wordmark` is the product name. The format module's color and type tokens do not include an image file, so the mark is a CSS variable beside the token files.

## Shared accent

`color.accent` is `#2f5d8a` in light and `#8fbbe6` in dark. The site, the docs theme, the portal, and the reports use it. Status colors (`success`, `danger`, `warning`) stay separate. Medal colors (`--bronze`, `--silver`, `--gold`, and the rest) still live in `@seikika/ui` theme.css. They were not in the light token file, so this change leaves them there.

## Adding a component

1. If it only needs paint, add a class in `@seikika/ui` `src/tokens.css` that uses the variables, and a story in `npm/report-ui/stories/` with the token values written in the story source.
2. If it is a page or a catalog view, add it to `@seikika/ui` or the app that owns the page. Do not add a hex accent there.
3. Add a Zag.js machine only when the component needs a composite widget such as a dialog, menu, or listbox. The cascade select is that listbox for a path of choices. Depend on Zag from `@seikika/ui`, not from this package.

Run `pnpm --filter @seikika/design check` after editing a token. The check fails if the CSS, the design-kit story, or the cascade-select story drifts from the JSON.
