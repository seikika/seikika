# Catalog schema and entity navigation review

Four reader tasks use the same three Storybook pages before and after the map changes. The baseline uses the report UI at `b859b3b6`. Its installation catalog lists an installation. All three baseline auditors found the declared target and allowed multiplicity missing. The OpenFGA workflow does expose its exact action. Readers reach the link after roughly five desktop viewport heights and return using the browser history.

## Readers and evidence

| Reader and entry | Success criterion |
| --- | --- |
| Portal operator opening the Reference Portal installation kind | Identify GitHubAppInstallation as the source of installedOn, Repository as its target, and permission for one installation to have many targets. |
| OpenFGA maintainer opening Claude Code PR Review | Name the exact action, usesAction relationship, and direction from workflow to action. |
| Maintainer following the action | Identify the originating workflow on the reached action and return to the workflow. |
| Maintainer using a 390-pixel phone | Read the whole action identifier, find its direction, and activate the link without hovering or scrolling the page sideways. |

The reference story projects the declaration and installation 4412 from the reference portal. The OpenFGA story uses the checked-in report with its complete action identifier. The workflow and action are captured as separate arrivals. Additional Chromium walks followed the peer, checked the incoming workflow link at the destination and exercised browser Back at both sizes. The task answers and criteria were registered before baseline capture. [Story fixtures](../../npm/report-ui/stories/maps.stories.ts) · [Reference declaration](../../examples/reference-portal/seikika.yaml) · [OpenFGA report](../../npm/report-ui/fixtures/openfga.json)

The review follows the repository’s design audit. Independent agents saw the tasks, rubric, rendered desktop and phone evidence and measurements. Each reviewed three routes at 1280 × 800 and 390 × 844 with light and dark color schemes. Browser checks also exercised the tasks. These reviewers stand in for portal users. The exercise did not include representative users, live identity-provider sessions, or direct screen-reader testing. [Audit procedure](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/SKILL.md) · [Scoring rubric](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md)

## Baseline

| Auditor | U1–U10 | J1–J4 | Tasks 1–4 |
| --- | --- | --- | --- |
| A | 1 3 2 2 2 2 2 3 3 2 | 3 2 2 3 | Fail, success with effort, success with effort, success with effort |
| B | 1 3 2 1 2 2 2 3 3 2 | 2 3 3 2 | Fail, success with effort, success with effort, success with effort |
| C | 1 3 2 1 3 2 2 2 3 2 | 3 2 2 3 | Fail, success with effort, success with effort, success with effort |
| **Median** | **1 3 2 1 2 2 2 3 3 2** | **3 2 2 3** | |

The schema omission was the only severity-4 baseline finding. On the workflow, the relationships section lists a campaign. The action appears under “Every field.” On the action, the inverse link appears under “Related entities.” The phone shows the full action identifier across four lines below technical diagnostics. These findings put schema integrity (U5) and wayfinding (U7) ahead of decorative changes. [Baseline kind page](evidence/catalog-maps-2026-12-10/before-installation-schema-desktop-light.png) · [Baseline workflow](evidence/catalog-maps-2026-12-10/before-workflow-relationships-desktop-light.png) · [Baseline phone](evidence/catalog-maps-2026-12-10/before-workflow-relationships-mobile-light.png)

## Findings fixed before panel review

The first implementation probe flagged a serious accessible-name mismatch on entity peer links in eight states. The links now use their rendered text for the accessible name and include a directional sentence. A second probe caught four desktop cases where that sentence wrapped in a one-pixel speech-only box. The desktop helper now occupies one clipped line and the mobile version wraps visibly. The integration tests select the peer by its actual accessible name, follow it and use Back. The schema test follows an outgoing declaration to its incoming side and verifies empty-search recovery. [Browser contracts](../../npm/report-ui/scripts/probe.mjs)

## Measurements

The first number is from the baseline. The second is from the implemented view. Page height is the full desktop document in pixels. Tokens such as a publisher name, direction and cardinality are included in the visible word counts.

| Story | Page height | Words above fold | Monospace share | Font sizes | Hue buckets |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reference Portal installation schema | 800 → 800 | 86 → 103 | 7.3% → 5.0% | 6 → 8 | 3 → 3 |
| OpenFGA workflow | 4,690 → 912 | 276 → 138 | 9.5% → 1.6% | 11 → 8 | 6 → 3 |
| OpenFGA action | 2,939 → 912 | 252 → 137 | 8.2% → 1.5% | 11 → 8 | 6 → 3 |

Both versions passed twelve focused story probes and had zero page-level horizontal overflow at 390 px. Desktop capture found one moderate landmark-region issue in the Storybook shell per story on both versions. Serious and critical axe counts were zero. An optional full baseline run was stopped to free the review machine for the final renders. [Schema focus](evidence/catalog-maps-2026-12-10/after-installation-schema-desktop-light.png) · [Workflow map](evidence/catalog-maps-2026-12-10/after-workflow-relationships-desktop-light.png) · [Workflow on a phone](evidence/catalog-maps-2026-12-10/after-workflow-relationships-mobile-light.png)

To reproduce, run `pnpm storybook:build` from the repository root. Run `node npm/report-ui/scripts/probe.mjs npm/report-ui/storybook-static --filter pages-catalog-maps`. For the full capture, serve that Storybook directory locally and run the design-audit capture script with `--storybook` set to its URL, `--stories pages-catalog-maps`, and `--ready '#report-body h2'`. The three stories use stable route and fixture values.

A separate 390 px keyboard walkthrough opened the published Seikika `command:report` hub. Enter on “76 more incoming · Open list,” followed by “Show 30” and “Show 19,” exposed all 79 rows with zero horizontal page overflow. This exercises overflow on a real report beyond the one-edge journeys used by the blind panel.

## Implemented views

| Auditor | U1–U10 | J1–J4 | Tasks 1–4 |
| --- | --- | --- | --- |
| A | 3 3 4 3 4 3 4 4 3 3 | 3 3 2 3 | All four succeeded |
| B | 3 3 4 3 4 3 4 3 3 3 | 3 3 2 3 | All four succeeded |
| C | 3 3 4 3 4 3 4 3 3 3 | 3 3 2 3 | All four succeeded |
| **Median** | **3 3 4 3 4 3 4 3 3 3** | **3 3 2 3** | **All four succeeded** |

Every auditor read the declaration and reported its many-target cardinality directly. The workflow and exact action now appear together in the first desktop viewport. On the phone the full peer link is visible in the first viewport, and a short vertical scroll exposes the repeated source–predicate–target sentence. Both task-targeted medians reached 4 from 2, and the maximum remaining issue severity was 2. With all twelve probes passing, the audit reached its stop criterion. [Arrived action with return path](evidence/catalog-maps-2026-12-10/after-action-return-desktop.png)

The agents separately confirmed the arrived action and browser Back from the walkthrough evidence. After the panel, a keyboard check focused and activated the named Return link with Enter at both widths. Each restored the workflow in map mode.

| Remaining finding | Severity | Disposition |
| --- | ---: | --- |
| An empty incoming lane precedes the sole outgoing peer on the phone | 2 | The complete peer is visible and all phone tasks succeeded. Compact empty directions are the first refinement to test for a narrow view. |
| The reference fixture header says “no data collected yet” alongside three entities and a declaration | 2 | Its projected fixture omits snapshot information. The shared header text deserves a separate review for snapshot-less reports. |
| Kind-title fallback splits “GitHub” as “Git hub” | 2 | The focused kind shows its exact identifier. Review acronym-aware titles across catalog surfaces and explicit display names on real installations. |
| Two sub-24-pixel elements are present in the desktop capture, alongside the moderate shell landmark finding | 2 | Axe found zero serious violations. Additional keyboard inspection measured the list summary and named return link at 23.25 px high. Both responded to keyboard navigation. Review target spacing and landmark coverage with the shared controls. |
| Link text repeats destination and publisher in the spoken relationship sentence | 2 | Preserve the complete direction and scoped source. Test the shortest equivalent description with screen-reader users. |
| A single connection repeats the count, and a newly reached peer can resemble the focus styling | 1 | Readers still identified the selected record and used the correct peer. A concise one-edge count and clearer focus styling are candidates for follow-up. |

Readers valued the explicit named return and relationship labels. The highest-reach opportunities identified by reviewers were a short sentence for a single relationship, remembered keyboard focus on Back, and a subtle indication of which peer the reader arrived from. The panel did not verify focus restoration or reduced-motion behavior.

**Individual records.** [Baseline A](evidence/catalog-maps-2026-12-10/before-review-a.md) · [Baseline B](evidence/catalog-maps-2026-12-10/before-review-b.md) · [Baseline C](evidence/catalog-maps-2026-12-10/before-review-c.md) · [Implementation A](evidence/catalog-maps-2026-12-10/after-review-a.md) · [Implementation B](evidence/catalog-maps-2026-12-10/after-review-b.md) · [Implementation C](evidence/catalog-maps-2026-12-10/after-review-c.md) · [Baseline metrics](evidence/catalog-maps-2026-12-10/before-metrics.json) · [Implementation metrics](evidence/catalog-maps-2026-12-10/after-metrics.json)
