# Can I rely on this result?

## One UX review, three questions

Start with the [UX design guide](../../../standards/design-panel.guide.yaml). Run `python3 -B verification/guide show design-panel` in this repository. Use the same process when changing the handbook’s reader. A change to the report does not require a new set of design principles.

| Question | Source of evidence | Decision |
| --- | --- | --- |
| Can a reviewer exercise the journey? | [Storybook review map and limits](../../../docs/design/storybook-review.md) | Readiness describes the review material. |
| What did the interface do? | The four browser checks below, the [handbook reading check](../../../standards/reading.yaml) for its own surface and the relevant story probes | Keep each observation bound to the artifact and input method. |
| What was the experience like? | [Design audit procedure](../../../docs/design/design-audit.md) and [rating anchors](../../../plugins/seikika-operator/skills/design-audit/references/rubric.md) | Report each task, each reviewer’s cited ratings and the fourteen medians. Keep [professional acceptance](../review/README.md) separate. |

### What would make this delightful?

Ask this during task selection. Pick an opportunity that makes the reader’s job easier. Keep its consequence visible alongside the usability requirement it could undermine.

| Dimension | Ask the reader | Challenge the design |
| --- | --- | --- |
| J1 First impression | What draws your eye and what can you decide? | A striking progress chart must leave an uncertain result visible. |
| J2 Feel of use | When you undo a filter, what changes and what can you do next? | Watch for an unexpected focus jump or a missing confirmation. Try reduced motion and keyboard input. |
| J3 Progress and pride | What did the team accomplish and which improvement is in reach? | Remove a required observation. The celebration must not turn a data gap into a win. |
| J4 Voice | Can you describe the problem and your next action in your own words? | Check that the empty state names the scope and a reversible action without blaming the reader. |

For example, a cleared search might correctly restore focus and still leave someone wondering which filter survived. Report the focus result and the J2 judgment separately. Capture a supporting before-and-after sequence. Record reader feedback in its own right. Simulated reviewers can identify possible friction but cannot speak for real users.

### Reproduce the panel calculation

The [clause](../../../standards/design-panel.yaml) evaluates facts from the [evidence contract](../../../standards/design-panel.contract.yaml). The [local adapter](panel.py) calculates medians and checks the shape of the record. The decision owner verifies the artifact hashes, task coverage, citations, independence, probe outcome and unresolved findings. Labels alone cannot establish any of these. Store private evidence under appropriate access controls.

Use a JSON object containing `current` and optionally `previous`. Each round records the SHA-256 digests of the brief (including tasks, rubric and targets) and rendered evidence inventory in `brief` and `render`, a `targets` list of dimension IDs, a boolean `probes` or null, and a `reviews` list. In each review keep a distinct `reviewer`, `ratings` keyed by dimension with pairs of integer score and citation, `tasks` keyed by task ID with outcome and walkthrough, all open `findings` as severity and explanation pairs, and three `opportunities`. Preserve the original record when the decision changes. See the [controlled examples](test_panel.py).

From the checkout root with the verifier on PATH, set PANEL to the retained JSON file. Run the following commands to inspect the medians and verify the round.

```sh
python3 -B verification/product/design/panel.py "$PANEL"
seikika-verify run standards/design-panel.yaml "$PANEL" --profile standards/design-panel.contract.yaml --json -- python3 -B verification/product/design/panel.py
```

The first panel establishes a baseline. Without a matching earlier brief, task set, targets and fresh panel, the comparison remains unknown. A failed probe or even one unresolved major finding still fails the round. A partial review cannot award a pass. A repeated low rating can meet the comparison rule while the design still needs work. Preserve each usability and delight rating and its cited evidence. Never average them into a release score.

## Observable report behavior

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

## Three decisions

Freeze the journey and delight hypothesis before design. For example, a maintainer can return to a stricter threshold and share its exact decision without retyping a digest. Challenge it by switching editions just before copying. A pleasant confirmation of the wrong result is a failure.

| Decision | Evidence | What remains open |
| --- | --- | --- |
| [Regression safety](../../../standards/design-panel.yaml) | Comparable panels and no targeted decline | A stable one still passes this comparison. |
| [Experience quality](../../../standards/experience-quality.yaml) | All required tasks, three traces, all fourteen medians at least three and no major findings or failed probes | A three still allows rough edges. |
| [Product excellence](../../../standards/product-excellence.yaml) | The same floor, an effortless J2 median and independently reviewed human benefit | This first trial targets interaction. Only claim the observed benefit on the reviewed journey. |

A comparison stopping rule cannot close the other two questions. Record a specific repair, owner and next observation for a failure or unknown. These two new checks are advisory while we calibrate them. A design lead still owns acceptance.

Supply the current panel in `current` and its preregistered task ID in `interaction_task`. Keep every trace and the independent benefit review on that task. Add an `interactions` map keyed by each reviewer's case-folded name. Each entry has the `render` digest, `task`, SHA-256 of the retained `trace`, and descriptions of the `action`, `feedback` and `recovery`. Omit the entry if evidence is missing. Never reconstruct a trace from screenshots. A failed recovery is an observation. Preserve it in the task outcome and score.

The separate optional `benefit` review names the same `render`, `brief` and `task`, an `owner`, an `evidence` digest, a `finding`, a boolean `confirmed` and a `source` of `human` or `simulation`. The owner must be outside the panel and retain a separate human record. Before accepting a human claim, the owner checks consent, attribution, the original task, contrary cases and the trace contents against the digests. These local observations are unauthenticated. A string saying human cannot establish identity. Keep restricted records private. The [test cases](test_panel.py) use synthetic records for both paths.

```sh
for rule in experience-quality product-excellence; do
  seikika-verify run "standards/$rule.yaml" "$TRIAL" \
    --profile standards/experience-quality.contract.yaml --json -- \
    python3 -B verification/product/design/quality.py
done
```
