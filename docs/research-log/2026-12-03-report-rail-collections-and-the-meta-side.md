---
date: 2026-12-03
pr: 340
commit: fd055e6f56
---

# Report rail, collections and the meta side

D01M8X97VNP9RWQ2N9CD8XBG9RP was checked from this checkout's Storybook build.
`node npm/report-ui/scripts/probe.mjs storybook-static` passed all 644 views: 161 stories at desktop
and mobile widths, in light and dark. Each view ran axe and its story contract. The contracts were
changed for the new rail and lists:
- the Assessments tab carries a count;
- `catalog/Campaign` lands on `campaigns`;
- a track, campaign, rubric or assessment links back to its own list ("All campaigns"), on its own
  side, and the list links to the same detail page;
- the other meta kinds link to the meta-catalog.

The first run found an axe contrast failure: status pills on the meta surface were translucent over
the tint. They now sit on the card color. `pnpm --filter @seikika/astro-report smoke`,
`federation.mjs` (the federation contract now goes through the one campaigns page, where each
child's campaign carries its source) and `federation-parity.mjs` passed. So did `pnpm check`,
`pnpm check:coupling`, `pnpm build`, `pnpm docs:build`, `cargo build`, and the report-ui node tests.

The first meta surface used the judged purple as a meta hue. [report-ux §7](../design/report-ux.md#7-standards-and-meta-standards)
rules that out, because a hue collides with the medals and with judged evidence. The surface is now
a double line on the tint, and `--color-meta` and `--color-meta-bg` equal muted and tint.
`node npm/design/scripts/check-tokens.mjs` passed. The ratchet first reported one regression:
`sdk-docs:@seikika/ui` lacked README reference sections for `CollectionView`, `ViewSwitch`,
`collection-view` and the `--meta` variables. With those added, `scripts/sdk-docs.mjs` reports
no gaps for the kit.

An independent Open Code Review of the staged change found one must-fix and five should-fixes. All
are fixed:
- a meta rubric's "View N runs" link carried two `?`;
- a scorecard search dropped `?view=grid` from the address;
- the meta-catalog counted every track and campaign but linked to the meta ones only; it now counts
  each list kind's items on their own side;
- a malformed path escape kept the report from mounting; `report-paths.test.mjs` now covers it;
- list pages kept the previous side's search text and layout key;
- the tracks and campaigns pages said there were none when every one was on the other side.

The OCR rules on `== null` and nested ternaries were left as they are, matching the surrounding code.

Not checked: screen-reader output of the meta rail labels beyond their accessible names, and the
grid layouts at widths between the probe's two.
