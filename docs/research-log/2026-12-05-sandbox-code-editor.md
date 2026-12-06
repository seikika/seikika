---
date: 2026-12-05
pr: 387
commit: 5df1618e5b
---

# Sandbox code editor

Chose CodeMirror 6 for the docs sandboxes (D01M949J9E8ZHE2Q9BGZ25S097S).

| What | Result |
|---|---|
| Bundle sizes, esbuild 0.28.2 minified, gzip -9, JavaScript and YAML | CodeMirror 6 (`basicSetup`, view 6.44.2) 173,752 B; Monaco 0.58.0 full package 1,209,379 B plus 27,901 B CSS and an editor worker (its `editor.api` ESM entry did not bundle through the package's exports); Ace 1.45.2 141,597 B; prism-code-editor 5.4.0 9,363 B |
| As built in `npm/site/dist` | Editor chunk 116,699 B gzipped; JavaScript language 32,250 B plus 8,757 B shared; YAML 5,070 B plus the same 8,757 B. Loaded after hydration on the workbench and playground pages only |
| Licenses (`package.json`) | CodeMirror, Monaco and prism-code-editor MIT; Ace BSD-3-Clause |
| Mobile | Monaco's README lists mobile browsers as not supported. CodeMirror's claim of touch and input-method support is from its documentation, not tested here beyond a 390 px Chromium viewport |
| Token contrast | The plain `--sl-color-<hue>` variables: 600 shades on light paper 5.4–6.6:1, 300 shades on dark ink 7.6–10.5:1. Starlight's `-high` variants failed (near-white on dark, too dark on light) |
| `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium node npm/report-ui/scripts/docs-simulators.mjs` | All 11 checks pass: typing, Tab indents and Escape-then-Tab reaches Run, an inline JavaScript syntax-error marker, the federation engine's problem as a gutter marker with its `at line 1 column N` tooltip, Reset clears both, axe-core (WCAG A/AA, serious and critical) in light and dark, and no overflow at 390 px. axe-core first flagged `.cm-scroller` as an unfocusable scroll area; `tabindex="0"` on the content fixed it |
| Not checked | Screen reader output, Firefox and Safari, real phone keyboards |
