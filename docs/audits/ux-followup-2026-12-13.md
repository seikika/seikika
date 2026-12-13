# Scorecard evidence on the report, 13 December 2026

**Panel verdict · pass.** 12 of 12 walkthroughs succeeded. Major observations went from 6 to 0. Of 14 median ratings, 4 improved, 10 held steady and 0 fell. See the [baseline](ux-design-2026-12-13.md) and [verified decision](evidence/ux-followup-2026-12-13/panel-decision.json).

All three reviewers found both Rust ceilings, pass counts and the excluded scorecard in the header. Recognition and hierarchy rose from 2 to 3. Wayfinding and pride rose from 3 to 4. The two lowest ratings are mobile density and consistency, both 2. I would put Clear search beside the query first, then keep the level badge and Filter control stable when switching between cards and grid.

## What changed

The shared report UI at `172c1744` addresses all six major observations from the first panel in three changes. The fixtures and scoring rules stayed fixed.

- A1, B1 and C1. The Rust header pairs each level with its own ceiling and pass count. Keyboard activation opens and focuses the corresponding checks. The header names the excluded scorecard separately.
- A2 and B2. Titles wrap at phone widths. Compare the [original](evidence/ux-design-2026-12-13/evidence/seikika/pages-seikika-for-seikika--language-rust-mobile-light.png) and [revised Rust page](evidence/ux-followup-2026-12-13/evidence/seikika/pages-seikika-for-seikika--language-rust-mobile-light.png).
- C2. The [workflow summary](evidence/ux-followup-2026-12-13/evidence/openfga/catalog_Workflow_view_cards-mobile-light.png) explains why all 11 workflows can count at none while an individual result shows bronze or gold. Each workflow counts once at its lowest applicable level.

## Independent comparison

Three new agent reviewers received the unchanged [tasks](evidence/ux-followup-2026-12-13/tasks.txt), [rubric](evidence/ux-followup-2026-12-13/rubric.md), captures, transitions and metrics. The revision in the frozen brief identifies the original fixture. The reviewers had no implementation notes or earlier scores. The [record](evidence/ux-followup-2026-12-13/panel.json) includes both panels, with answers and citations. These are judgments from rendered evidence. Human comprehension, time to answer and assistive technology remain untested.

| Task | Original successes | D | E | F |
| --- | ---: | --- | --- | --- |
| Leading language | 3/3 | success | success | success |
| Rust status and proof | 3/3 | success | success | success |
| Provisional bronze | 3/3 | success | success | success |
| Keyboard recovery | 3/3 | success | success | success |

Scores run from 0 to 4. A 2 means effort, a 3 means success with rough edges and a 4 means effortless. The first ten measure usability and the last four measure delight.

| Dimension | Prior median | D | E | F | New median |
| --- | ---: | ---: | ---: | ---: | ---: |
| U1 Answer first | 3 | 3 | 3 | 3 | **3** |
| U2 Reader’s language | 3 | 3 | 3 | 3 | **3** |
| U3 Recognition over recall | 2 | 3 | 3 | 3 | **3** |
| U4 Hierarchy | 2 | 3 | 2 | 3 | **3** |
| U5 Data integrity | 3 | 3 | 3 | 3 | **3** |
| U6 Consistency | 2 | 3 | 2 | 2 | **2** |
| U7 Wayfinding | 3 | 4 | 4 | 4 | **4** |
| U8 Honest states | 4 | 4 | 4 | 4 | **4** |
| U9 Accessibility | 3 | 3 | 3 | 3 | **3** |
| U10 Density and responsiveness | 2 | 2 | 2 | 2 | **2** |
| J1 First impression | 3 | 3 | 3 | 3 | **3** |
| J2 Feel of use | 3 | 3 | 3 | 3 | **3** |
| J3 Progress and pride | 3 | 4 | 4 | 4 | **4** |
| J4 Voice | 3 | 3 | 3 | 3 | **3** |

## Costs and remaining findings

All 812 story views passed. Both panels used the same five routes at 390 × 844 and 1280 × 800 in light and dark. The new [capture inventory](evidence/ux-followup-2026-12-13/render.sha256) covers all 30 inputs. On the [Seikika](evidence/ux-followup-2026-12-13/evidence/seikika/metrics.json) and [OpenFGA](evidence/ux-followup-2026-12-13/evidence/openfga/metrics.json) routes, horizontal overflow and serious axe nodes stayed at zero. The moderate region warning remained. Rust gained 30 pixels in desktop height and Workflow gained 34. The other heights held steady. Small target counts stayed at 1 on Overview, 5 on Rust, 2 on Workflow and 3 on each document state.

A separate keyboard check used the same failed search on both builds. With the page at the top, Clear search starts at 863 px on a 390 × 844 screen, 19 px below the fold. At 320 × 568 it starts at 947 px. The control and field kept their original positions at 320, 390, 430 and 1280 px. Enter restored focus and retained the level filter in all eight trials.

The new panel recorded these observations, ordered by severity. Repeated observations count separately. Earlier minor findings remain in the baseline until checked individually.

- **2 · D** D1 open U10. Mobile OpenFGA navigation, Schema map and kind controls push both recovery actions and all workflow results below the fold. Collapse secondary navigation and put Clear search beside the query.
- **2 · D** D2 open U5. Rust desktop compares 20 shares within a stated 45-language population. Label the inclusion rule and omitted count alongside the rank.
- **2 · D** D3 open U1. Overview gives 99.8% profile coverage more weight than Rust 53.9%. Highlight the leading language and its byte share in the heading.
- **2 · D** D4 open U2. The mobile Claude card repeats the workflow path across four lines. Keep one readable path and expose the full ID on demand.
- **2 · D** D5 open U9. Metrics flag five small targets on Rust, three in each Doc state and a moderate region issue per view. Check target bounds and spacing, enlarge undersized controls to 24 px and place stray content in landmarks.
- **2 · D** D6 open U4. Seikika’s 12,193 px Overview puts detailed status after 39 inventory kinds. Move the summary and blocker above a collapsible inventory.
- **2 · E** E01 open · U10. Mobile Doc ends at the no-match message in both themes. Collapse secondary navigation and put Clear search beside the query.
- **2 · E** E02 open · U4. Overview's 18 profile tags push the repository status down. Summarize them behind a count and move the status link above the list.
- **2 · E** E03 open · U5. Rust's highest of 20 under a 44-peer heading leaves the denominator unclear. Specify which languages have comparable byte shares.
- **2 · E** E04 open · U6. Doc Grid moves Filter and drops the none badge styling. Preserve the toolbar position and reuse the same level badge.
- **2 · E** E05 open · U9. Metrics flag one to five small targets per view. Check their spacing and give isolated controls at least 24 × 24 px hit areas.
- **2 · E** E06 open · U2. Workflow cards repeat the YAML path above the checks. Keep one path and tuck the full ID into details.
- **2 · F** F1 open · U10. Mobile Workflow shows no cards and mobile empty Doc cuts off before recovery actions. Collapse secondary navigation and move Clear search alongside the query.
- **2 · F** F2 open · U6. Rust desktop shows a gold dot in Languages and a peach square beside 53.9%. Label the dot’s scorecard basis and distinguish level icons from language colors.
- **2 · F** F3 open · U5. Rust desktop compares 44 peers but ranks share among 20. Identify which languages have comparable byte shares and give the denominator beside the chart.
- **2 · F** F4 open · U1/U4. Overview emphasizes 99.8% coverage over the leading language and lists 18 profile gaps before status. Feature Rust and 53.9% in the heading and disclose the gap list on demand.
- **2 · F** F5 open · U2. The Workflow desktop and mobile cards repeat each YAML path. Retain one readable path and place the full identifier in details.
- **2 · F** F6 open · U9. Metrics report 1–5 small targets and a moderate region issue on every sampled page. Check target spacing, enlarge controls to at least 24 px and include stray content in landmarks.
- **2 · F** F7 open · U3/J4. Doc uses “none” without the Workflow explanation and calls documents entities in the empty state. Explain the level and name documents directly.
- **1 · D** D7 open U6. The Doc Grid loses the none badge shape and changes casing. Reuse the card badge in the level cell.
- **1 · D** D8 open U3. Rust desktop language list uses unexplained status dots. Add a short key to the list header.
- **1 · E** E07 open · J4. Doc's card footer describes the grid's first visible fields. Shorten it to ‘Choose which details appear in Grid → Columns.’
- **1 · F** F8 open · U6/J2. Grid changes the none badge into plain text and shifts Filter away from search. Reuse the badge and anchor Filter in the same toolbar position.

## What to try next

First, shorten the path to recovery on phones. All three reviewers flagged how far the reader has to scroll. Then preserve the level badge and Filter position when changing layouts. The original and new recovery frames are identical, so any change in ratings for that task reflects reviewers’ judgments.

For delight, lead with a linked sentence giving the leading language and its share. All three reviewers suggested connecting the label and quantity more closely. Then highlight the matching chart segment when the link has focus. Defer extra celebration until the navigation leaves more room for the task. The [panel record](evidence/ux-followup-2026-12-13/panel.json) preserves all nine suggestions. One passing comparison does not establish a stable plateau.

## Replay the verdict

Run these commands from the repository root with the verifier installed. The [panel contract](../../standards/design-panel.contract.yaml) requires fresh reviewers, comparable targets, passing probes, no major findings and no decline.

```sh
study=docs/audits/evidence/ux-followup-2026-12-13
python3 -B verification/product/design/panel.py "$study/panel.json"
seikika-verify verify standards/design-panel.yaml "$study/panel.json" "$study/panel-receipt.json" --profile standards/design-panel.contract.yaml --json
```
