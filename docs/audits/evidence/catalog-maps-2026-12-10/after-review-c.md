# Catalog maps, independent rendered review C

## Reader tasks

Screenshots below use shortened story names. “Workflow mobile light” refers to the 390 px landing screenshot. The separately named workflow-link and action-return captures show the recorded journey.

| Task | Outcome | Steps from the supplied landing view | Answer, evidence and biggest obstacle |
|---|---|---|---|
| 1. Read the installation declaration | Success | Desktop, 0 clicks or scrolls | The selected kind is GitHubAppInstallation. Its outgoing installedOn declaration targets Repository. One installation may have multiple Repository targets. The installation schema desktop light card explicitly says “Many targets allowed per Git hub app installation.” The secondary line carries the cardinality and the unusual spelling slows recognition of GitHub. |
| 2. Identify the workflow's action and direction | Success | Desktop, 0 clicks or scrolls | Claude Code PR Review is the source of usesAction. The arrow terminates at auth0/auth0-ai-pr-analyzer-gh-action. Workflow desktop light shows the exact predicate on the connector and the complete peer name in the outgoing card. The desktop identifier wraps onto a second line. |
| 3. Follow the action and return | Success | 1 peer activation and 1 browser Back on both devices. Scroll count unrecorded. | The independent action landing screenshot names Claude Code PR Review under Incoming 1, providing a visible route to the workflow. The workflow-link and action-return captures show the forward link and the contextual “Return to Claude Code PR Review” link after following it. Both walk JSON files record the actual action heading and browser Back restoring the workflow heading and identical URL. The biggest obstacle is distinguishing the incoming card’s relationship description from an instruction to follow the edge forward. Clicking the explicit Return link or the incoming peer was not recorded. |
| 4. Identify and continue on a 390 px phone | Success | 0 clicks or scrolls to identify source, direction and peer link. A short downward scroll reveals the entire repeated arrow sentence. 1 tap to follow. | Workflow mobile light shows Claude Code PR Review in focus and the complete, underlined auth0/auth0-ai-pr-analyzer-gh-action link under Outgoing 1, with “Uses action” below it. The exact usesAction token is visible at the bottom edge. Workflow-link-mobile shows the full sentence. Mobile walk records the action destination and probe reports 0 horizontal overflow. The empty incoming section pushes the answer near the fold. |

## Rubric

| Dimension | Score | Evidence |
|---|---|---|
| U1 | 3 | Workflow desktop light puts the arrow and peer in one row. Workflow mobile light places navigation, search and the empty incoming group before the peer, close to the bottom edge. |
| U2 | 3 | Workflow desktop light pairs “Uses action” with the exact predicate. Installation schema desktop light repeatedly spells GitHub “Git hub.” |
| U3 | 4 | Installation schema desktop light keeps “Many targets allowed” with Repository and installedOn. Action mobile dark spells out the source, predicate and target beneath the incoming workflow. |
| U4 | 3 | Workflow desktop light sets the selected workflow apart with a blue border and the peer with an underlined link. The search control still earns prominent space for one result, particularly on mobile. |
| U5 | 4 | Workflow desktop light and action desktop light preserve the same arrow direction when focus switches ends. The schema gives one visible declaration and separately labels its allowed multiplicity. |
| U6 | 3 | The blue-edged selected card persists across schema and record views in both themes. Installation schema desktop light uses “Selected kind,” while the workflow uses “In focus” for the analogous position. |
| U7 | 4 | Breadcrumbs identify the active entity, action-return-desktop names the prior workflow and both recorded walks restore the original URL with browser Back. |
| U8 | 3 | “None visible,” “No incoming declaration shown” and snapshot details scope the visible evidence. The installation header also says “no data collected yet” alongside a populated catalog, leaving the scope of “data” unclear. Filtered-empty, unknown and skipped examples were unavailable. |
| U9 | 3 | Metrics report zero serious axe nodes across all three stories and two small targets on each record map. A moderate region finding appears once per story. The peer is underlined and mobile direction is explicit in text. Keyboard interaction and measured contrast were unavailable. |
| U10 | 3 | The 390 px captures stack nodes and wrap titles without horizontal page overflow in the probe. Workflow mobile light uses a sizable band for the empty incoming section, pushing the answer down. No dense graph is represented. |
| J1 | 3 | The dark portal masthead, warm light background, blue selected node and directed connector create a recognizable composition in workflow desktop light. Desktop action and workflow both leave much of the canvas blank below a single link. |
| J2 | 3 | The two walks demonstrate reversible navigation and a contextual return cue. The evidence does not establish keyboard focus behavior, animation or response time. |
| J3 | 2 | Workflow desktop light reports “1 of 1 visible connection shown.” The named return link preserves a trace of the reader's path, though the count itself measures the view rather than the reader’s exploration. |
| J4 | 3 | “Find a connection” and “Return to Claude Code PR Review” describe reader actions directly. “1 of 1 visible connection shown” and “Git hub app installation” sound machine-generated. |

## Findings in priority order

| ID | Dimension | Severity | Evidence | Recommendation |
|---|---|---|---|---|
| C1 | U10 | 2 | Workflow mobile light devotes an entire group to Incoming 0 before the sole outgoing result. | Compress empty directions into a single line on phones to bring the complete relationship above the fold. |
| C2 | U9 | 2 | Metrics count two small targets on each record page and one moderate region issue on all three pages. The report does not identify the targets. | Locate each flagged element, give small controls a 24 px target or qualifying spacing, and place the reported content in an appropriate landmark. |
| C3 | U8 | 2 | Reference Portal masthead says “no data collected yet,” while the same screenshot displays three entities and a declaration. | Name the particular kind of collection or snapshot that is pending. |
| C4 | U2 | 1 | Installation heading, navigation and cardinality caption all use “Git hub app installation.” | Use “GitHub App installation” as the displayed kind name and retain GitHubAppInstallation as its identifier. |

## Three joy opportunities, ranked by likely exposure

1. On either record view, turn the existing connection count into a short human sentence when there is only one result, such as “This workflow uses one action.” Keep the exact predicate on the edge.
2. When a reader pivots, give the incoming peer they just came from a clearly legible, temporary focus treatment so the same connection is recognizable in its new position. Respect reduced motion.
3. When browser Back restores the workflow, restore keyboard focus to the action link that began the journey. This would let readers retrace the path without hunting for their place. The recordings do not establish current focus restoration.

## Verification limits

The supplied states cover one declared schema connection and one direct workflow connection. Search, list expansion, Fields, “Open record,” explicit return-link activation, keyboard and assistive-technology navigation, contrast ratios, dense graphs and navigation from the full catalog into these landing views were outside the recorded journey. No time-to-answer or transition duration was measured.
