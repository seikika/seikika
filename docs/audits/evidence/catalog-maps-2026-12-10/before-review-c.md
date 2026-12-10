# Catalog relationship walkthrough · independent review C

Evidence keys refer to screenshots whose names start with `pages-catalog-maps--`. **I** is installation-schema, **W** is workflow-relationships, and **A** is action-relationships. “Full” means desktop-light-full, “fold” means desktop-light, and “phone” means mobile-light or mobile-dark. The estimates below count 800 px desktop viewport advances. The traversal records are walk-desktop.json and walk-mobile.json. The workflow-link and action-return captures show the outgoing and incoming links on each viewport.

## Reader tasks

| Task | Outcome | Steps and answer | Biggest obstacle |
|---|---|---|---|
| T1 · Installation schema | Fail | 0 clicks, entire 800 px page visible. I full identifies the source GitHubAppInstallation, one record (4412), and a sibling Repository catalog. Neither the installedOn declaration nor its target or cardinality is shown. | Sibling kinds and inventory counts cannot establish what each installation is allowed to reference. |
| T2 · Outgoing action | Success with effort | 0 clicks, approximately five viewport advances to the last field. W full ends with “Uses action” and an underlined auth0/auth0-ai-pr-analyzer-gh-action. Claude Code PR Review is the source of usesAction and the action is its target. | The heading “How does it relate to the rest?” leads to campaigns and tracks and gives no indication that the outgoing relation is further down. |
| T3 · Follow and return | Success with effort on desktop and phone. | From W, about five desktop viewport advances expose the action link. Both walks record one forward click to the exact action and one browser Back to the original workflow URL and title. Independently, about two desktop viewport advances in A full reveal “Incoming” → “Uses action (1)” → “Claude Code PR Review.” Both live arrival records identify the same workflow link by its destination, and both action-return captures show it under “Incoming.” The recorded return used browser Back. | The outward link lives at the end of “Every field,” while the return link lives in “Related entities.” |
| T4 · Phone | Success with effort | Scroll from W phone to the final field (gesture count unrecorded). In workflow-link-mobile.png, “Uses action” labels the complete underlined auth0/auth0-ai-pr-analyzer-gh-action, which wraps across four lines. Claude Code PR Review uses that action. One tap reaches the matching action heading in walk-mobile.json. The page has zero measured horizontal overflow. | The field sits below a long block of technical findings, with no cue in the landing viewport. |

## Rubric

| Dimension | Score / 4 | Evidence |
|---|---:|---|
| U1 · Answer first | 1 | I fold shows inventory and search. W fold shows scorecards and job metrics. A fold gives the incoming count but omits the workflow name. |
| U2 · Reader’s language | 3 | W and A fold give the workflow a human title, define both kinds and put machine IDs below their titles. I fold renders the brand as “Git hub app installation” and uses the plural “1 git hub app installations.” |
| U3 · Recognition over recall | 2 | A full groups “Incoming,” “Uses action (1)” and the workflow link. W full separates its “Uses action” field from its relationship section, requiring the reader to remember the current subject. |
| U4 · Hierarchy and scent | 1 | W full gives “How does it relate to the rest?” a strong heading and routes the eye toward a campaign. The requested action has the same visual priority as other raw fields near the bottom. |
| U5 · Data integrity | 3 | A fold distinguishes the one workflow using this action from the comparison group of 28 other action dependencies. W full labels its single outgoing relation in words. I full supplies inventory counts but no encoding for declaration cardinality. |
| U6 · Consistency | 2 | W and A full use recognizable underlined peer links and matching shell layouts. Their incoming and outgoing ends occupy differently named sections. |
| U7 · Wayfinding and control | 2 | W and A fold show kind breadcrumbs and active list items. Both static peer links are identifiable after substantial scrolling. The walks confirm that the action opens with a reciprocal workflow link and browser Back restores the exact workflow URL. Placement still requires effort. |
| U8 · Honest states | 2 | W full distinguishes an unconfirmed level from failed checks, explaining that three checks did not run. I fold explains the lack of a scorecard but leaves the availability of schema information unclear. W full leaves the outgoing relationship out of the apparent relationship inventory. |
| U9 · Accessibility | 3 | All three metrics summaries report zero serious axe nodes and one moderate region issue. The W and A summaries each record one small target. W full and A full use text and underlines for peer links. Keyboard and focus behavior remain unverified. |
| U10 · Density and responsiveness | 2 | W is 4,690 px tall on desktop with 143 interactive elements. W phone has no landing cue. The scrolled phone capture has a fully legible link, wrapped across four short lines, and the mobile overflow metric is zero. |
| J1 · First impression | 3 | W fold and phone have a clear entity title, colored level labels, compact charts and a recognizable dark header. I fold leaves much of the card empty while the declaration is missing. |
| J2 · Feel of use | 2 | W full and A full show conventional links. The walks verify the heading change and reliable browser Back. The action-return images confirm a visible reciprocal link on both devices. Hunting for the outgoing field interrupts the round trip. |
| J3 · Progress and pride | 2 | W full acknowledges Bronze on CI speed and names three checks needed to confirm reliability. These progress cues support scorecard work. A full has a known incoming count, but arriving at the peer gives little confirmation of which relationship the reader followed. |
| J4 · Voice | 3 | W full asks “What is it?” and explains the unconfirmed level conversationally. I fold spends its closing message explaining card/grid mechanics and leaves the installation rule unstated. |

## Findings

| ID | Dimension | Severity / 4 | Evidence | Recommendation |
|---|---|---:|---|---|
| C1 | U1, U5 | 4 | I full contains no rendered declaration. Neither the two Repository records nor the single installation specifies the relationship limit. | Show source kind, relation, target kind and declared per-source cardinality together above the installation list. |
| C2 | U1, U10 | 3 | W phone ends at the comparison metrics. The scrolled workflow-link-mobile capture shows the working link after technical findings, broken into four lines. | Place a wrapping, text-labeled action link and direction near the workflow title at phone width. |
| C3 | U3, U4, U6 | 3 | W full directs the reader to campaigns at its relationship heading, then reveals the peer five viewports from the landing view. A full places its reciprocal link in that relationship section. | Put outgoing and incoming peers in a predictable location on both pages, with the direction in the label. |
| C4 | U7 | 2 | A fold says “Used by workflows 1.” The only named incoming link appears below the scorecard and remediation instructions. | Make the count lead to the named workflow, or show the name beside the count when there is just one. |
| C5 | U2, J4 | 1 | I fold uses “Git hub app installation” and “1 git hub app installations.” | Preserve GitHub capitalization and use the singular count form. |

## Joy opportunities, ranked by reach

1. Greet readers on each entity with a compact sentence they can read aloud, with the peer name as its link. Use the active voice on the workflow and the passive voice on its action.
2. On arrival from a peer, briefly highlight the reciprocal link and keep a visible return path. A round trip should make the connection recognizable from either end.
3. Pair the installation rule with one concrete example from the catalog, distinctly labeled as an example. Give the operator both the abstract rule and something familiar to recognize.
