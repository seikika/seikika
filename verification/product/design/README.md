# Can I rely on this result?

The report design owner in the maintainer group decides which journeys need protection. The UI team owns the [browser adapter](../../../npm/report-ui/scripts/product.mjs). It measures the live English report in Chromium with reduced motion using the [OpenFGA snapshot](../../../npm/report-ui/fixtures/openfga.json). The four definitions can travel separately from the adapter.

Keep the current scope, confidence in the result and next reversible action together. A developer might close an incident after seeing an empty list, or approve a change based on an unqualified level. Check what they can establish and how they can recover.

| Scenario | What the adapter observes | Definition |
| --- | --- | --- |
| Clear a search miss | At 1280 CSS pixels, start in Doc cards restricted to lowest level none. Verify the single expected document. Type a known miss, check zero status and result count, Tab to Clear search and press Enter once. Inspect the input, URL, filter chip, layout and exact IDs. | [Restore scope](restore.yaml) |
| Continue typing | Reuse the same observation. Check the active element and whether the field accepts input. | [Return focus](focus.yaml) |
| Switch to the grid | Repeat the starting state and switch layouts. Require the collection header to show 1 of 18 docs and only the expected entity link in each layout. | [Keep counts consistent](layout.yaml) |
| Compare levels | At 390 and 1280 CSS pixels, inspect the Claude Code PR Review card. CI reliability has an unknown bronze requirement. CI speed has only higher-level gaps. Check each bronze label and the presence or absence of the word provisional on its own row. | [Qualify uncertain results](provisional.yaml) |

## Reproduce one observation

From the checkout root with the workspace dependencies, Playwright Chromium and [verification CLI](../../README.md) installed, build a fresh report. Set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` to use an existing Chromium. Use an absolute path in `VERIFY` for a custom CLI build.

```sh
pnpm --filter @seikika/astro-report build
node npm/report-ui/scripts/product-check.mjs
dir=$(mktemp -d)
verify=${VERIFY:-target/verification/debug/seikika-verify}
node npm/report-ui/scripts/product.mjs fixture > "$dir/report.html"
"$verify" measure "$dir/report.html" --save "$dir/search.json" -- node npm/report-ui/scripts/product.mjs search
"$verify" verify verification/product/design/restore.yaml "$dir/report.html" "$dir/search.json"
"$verify" verify verification/product/design/focus.yaml "$dir/report.html" "$dir/search.json"
```

The subject contains the actual bundled template, client code and snapshot. The adapter refuses any other bytes. Measure `layout` and `provisional` with distinct receipt paths. Keep the source revision, build, browser and producer identity with the run. A failed setup, missing selector or unsupported fixture cannot prove compliance. If keyboard activation is unavailable on the loaded empty state, restoration fails and subsequent focus remains unknown.

[Browser controls](../../../npm/report-ui/scripts/product-check.mjs) exercise zero matches from filters, keyboard recovery, transparent or clipped qualifications and over-qualification. The visibility test samples the center of each word after bringing its row into view. It checks geometry, opacity, simple transparency and occlusion. A passing sample leaves contrast, partial clipping, assistive speech, reader interpretation and other locales open. The [behavior vectors](vectors.json) exercise the comparisons only.

For visual review, ask a developer to decide which bronze they can rely on, explain what zero covers and recover their previous subset using their own input method. Capture the exact snapshot, rendering, viewport, answer, observation and any objection. A mistaken reading merits review even when all checks pass. Local requirements for focus restoration and uncertainty wording reflect these tasks. [WCAG 2.2](https://www.w3.org/TR/WCAG22/) informs keyboard operation, focus order, reflow and status messages. This sample cannot certify accessibility.
