# Independent rendered review B

Screenshot references below omit the common prefix `pages-catalog-maps--` and file extension. Full-page distances are estimates in 800 px desktop viewports. walk-desktop.json and walk-mobile.json record the followed action and browser Back. workflow-link-desktop.png and workflow-link-mobile.png show the scrolled outgoing link.

## Reader tasks

| Task | Outcome | Steps from landing and answer | Biggest obstacle |
|---|---|---|---|
| 1. Installation declaration | Fail | Inspect catalog, 0 clicks or scrolls. The heading identifies GitHubAppInstallation. Repository has two catalog entries and card 4412 is visible, but neither provides a declaration or its per-installation maximum. See installation-schema-desktop-light-full. | The catalog presents instances without the schema for installedOn. |
| 2. Workflow dependency | Success | About five screenfuls down, 0 clicks. The last row of Every field reads “Uses action” and links auth0/auth0-ai-pr-analyzer-gh-action. Read with the workflow title, this gives Claude Code PR Review → usesAction → auth0/auth0-ai-pr-analyzer-gh-action. The label uses plain words. See workflow-relationships-desktop-light-full. | The heading “How does it relate to the rest?” offers only “Campaigns and tracks” on this workflow, so a reader must keep searching. |
| 3. Follow and return | Success in the static views and recorded walkthroughs. | Scroll to the workflow’s outgoing field and follow the action (1 click). On arrival, scroll to Related entities → Incoming → Uses action (1), which names and links Claude Code PR Review on both sizes in action-return-desktop.png and action-return-mobile.png. The walks identify the same peer by its destination and confirm browser Back (1 action) restores the exact original workflow URL and heading. Activation of the incoming link itself was not recorded. | Outgoing and incoming appear in different sections, requiring a fresh search on arrival. |
| 4. Phone | Success with effort | Scroll from the workflow to the bottom field, 0 clicks to answer. The number of gestures was not recorded. workflow-link-mobile.png shows “Uses action” beside the full underlined auth0/auth0-ai-pr-analyzer-gh-action, wrapped across four lines. Claude Code PR Review is the source, and one click reaches the action in walk-mobile.json. No hover is needed and metrics.json reports 0 page overflow. | The first phone viewport offers no shortcut, and the reader must reconstruct the identifier across four short lines. |

## Rubric scores

| ID | Score /4 | Evidence |
|---|---:|---|
| U1 | 1 | installation-schema-desktop-light leads with one entity and “No scorecard rates this kind.” workflow-relationships-desktop-light leads with scores and peer distributions. Neither supplies the requested relationship answer. |
| U2 | 3 | “Uses action” and “Incoming” are readable in the full workflow and action views. “Git hub app installation” splits a familiar name in installation-schema-desktop-light. |
| U3 | 2 | action-relationships-desktop-light-full puts “Incoming,” “Uses action (1)” and the workflow together. The workflow’s final field requires remembering the title several screens earlier. |
| U4 | 1 | workflow-relationships-desktop-light-full directs attention to several large score sections. The apparent relationship section points to a campaign, while the fine-print last field answers the task. |
| U5 | 2 | action-relationships-desktop-light gives a numeric workflow count and a comparison set. installation-schema-desktop-light displays record counts only, which cannot answer a cardinality question. |
| U6 | 2 | The full action and workflow screenshots use consistent blue links but place opposite ends of the same relationship in Related entities and Every field respectively. |
| U7 | 2 | Catalog/kind breadcrumbs and selected items orient desktop readers. action-relationships-desktop-light-full has a named return link. workflow-relationships-mobile-light lacks a visible route to that link’s peer. |
| U8 | 3 | workflow-relationships-desktop-light-full explains that three checks did not run and what passing them would mean. installation-schema-desktop-light explicitly labels the unrated kind, but leaves its relationship information unexplained. |
| U9 | 3 | metrics.json records 0 serious axe nodes, one moderate region issue per page, and one small target on each detail page. Underlined peer links carry meaning independently of colour in both desktop full captures. Keyboard and focus behaviour are unverified. |
| U10 | 2 | metrics.json gives 4,690 px for the desktop workflow and 0 mobile overflow. workflow-link-mobile.png shows the intact peer in four lines at the foot of a long field list. The first phone viewport provides no shortcut. |
| J1 | 2 | The charcoal masthead and warm canvas give the desktop pages a recognisable identity. In workflow-relationships-desktop-light-full the same bordered section treatment repeats through several screens. |
| J2 | 3 | walk-desktop.json and walk-mobile.json show confirmation through the action heading after the recorded pivot, then restoration of the original workflow URL and heading with browser Back. Underlined peer links are recognisable in both scrolled captures. Focus, motion and a return through the inverse link remain unverified. |
| J3 | 3 | workflow-relationships-desktop-light-full identifies Bronze on CI speed and describes how to confirm Bronze on reliability. The action view says one rule stands in the way. These are concrete milestones. |
| J4 | 2 | “What is it?” and “Where does it live?” speak plainly in workflow-relationships-desktop-light-full. The installation catalog ends with an explanation of the grid’s first visible fields while the reader is looking for a declaration. |

Usability 21/40. Joy 10/16.

## Findings

| ID | Dimension | Severity | Evidence | Recommendation |
|---|---|---:|---|---|
| B1 | U1/U5 | 4 | installation-schema-desktop-light-full has ample space below the one record, but shows neither installedOn nor its target limit. | Display the declared source, relation, target kind and per-source multiplicity beside the kind heading. Distinguish the declaration from observed instance counts. |
| B2 | U4/U6 | 3 | workflow-relationships-desktop-light-full places the peer below Every field, outside the relationship section. The incoming link on the action uses a different layout. | Put both directions in a consistently located relationship section and expose its anchor or summary near each title. |
| B3 | U10/U7 | 3 | workflow-relationships-mobile-light has no shortcut. workflow-link-mobile.png shows that the functioning link comes after a dense block of diagnostics and splits the peer identifier across four short lines. | Give the phone a nearby action link with a directional verb and enough space to read the peer. |
| B4 | U9 | 2 | metrics.json identifies one small target on each detail page and a moderate region issue on all three. The affected controls are unspecified. | Locate the flagged nodes, enlarge targets and place unlandmarked content in an appropriate region. |
| B5 | U2 | 1 | installation-schema-desktop-light displays “Git hub app installation” above “GitHubAppInstallation.” | Preserve the GitHub brand spelling in the human-readable title. |

## Joy opportunities, in encounter order

1. Let readers scan the two endpoint names in a compact, plain-language sentence directly beneath the page title, with the peer as the link.
2. On arrival at a linked action, present its incoming workflow using the same names and directional language, with an immediate return link.
3. Pair the catalog declaration with a separately labelled instance example when available. An operator can see how the installation rule applies to an actual record.
