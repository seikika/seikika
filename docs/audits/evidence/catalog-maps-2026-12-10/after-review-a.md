# Independent rendered audit A

## Task walkthrough

| Task | Outcome | Steps from landing | Answer, evidence and biggest obstacle |
|---|---|---|---|
| T1 Installation declaration | Success | 0 clicks, 0 scrolls on desktop | The selected GitHubAppInstallation has an outgoing installedOn declaration to Repository. “Many targets allowed per Git hub app installation” explicitly permits multiple repositories for one installation. The installation desktop light view puts this decisive line in the smallest text on the target card. |
| T2 Workflow dependency | Success | 0 clicks, 0 scrolls on desktop | Claude Code PR Review → usesAction → auth0/auth0-ai-pr-analyzer-gh-action. The workflow desktop map labels the right-pointing arrow and links the exact action. The identifier wraps across two lines, which adds a brief transcription check. |
| T3 Follow and return | Success | 1 peer activation, 1 browser Back | The standalone action map places Claude Code PR Review under Incoming 1, pointing toward the selected action. Both action-return screenshots also show “Return to Claude Code PR Review.” Both recorded walks reached the action, found the incoming workflow, and restored the original workflow heading and exact URL with browser Back. The dedicated return link was visible, but the walks exercised browser Back. The main obstacle on phone is the distance between the return link and the incoming workflow that confirms it. |
| T4 Phone direction and link | Success | 0 taps to identify the link, 1 short vertical scroll to read the full repeated relationship, 1 tap to follow | On the 390 px workflow view the entire underlined auth0/auth0-ai-pr-analyzer-gh-action link appears under Outgoing 1, with “Uses action” below. The workflow-link mobile image shows the complete Claude Code PR Review → usesAction → action statement. The phone walk confirms the destination. A zero-count incoming section pushes the outbound card toward the fold. The measured page overflow is 0. |

## Rubric

| Dimension | Score | Evidence |
|---|---:|---|
| U1 | 3 | The workflow desktop arrow answers in the first viewport and the installation target card states multiplicity. On phone, search and Incoming 0 precede the only workflow dependency. |
| U2 | 3 | “Uses action” and “Many targets allowed” explain technical identifiers at their point of use. The installation title renders the brand as “Git hub” in the heading and sidebar. |
| U3 | 4 | Both desktop entity maps label the arrow between named endpoints. The phone cards restate both ends and relation in reading order. Installation cardinality appears beside Repository. |
| U4 | 3 | The tinted selected node and underlined peer guide the eye in both themes. The workflow phone gives a single-connection search and an empty section priority over the peer. |
| U5 | 4 | The desktop arrow always points workflow to action, even after the selected entity changes. Installation multiplicity appears as a statement separate from “Outgoing 1,” the number of visible declarations. |
| U6 | 3 | Both entity maps use identical placement and typography for focus, incoming, and outgoing on desktop, and repeat the pattern on phones. The installation diagram changes the label to “Selected kind” and uses a plain connector where the entity maps use labeled arrows. |
| U7 | 4 | The action-return views name the preceding workflow in a return link. Both walk files verify an action-specific URL and exact workflow URL restoration on Back. The standalone action view also exposes the incoming workflow as a link. |
| U8 | 4 | The schema says “No incoming declaration shown.” Entity maps pair a zero direction count with “None visible,” show the visible connection denominator, and identify snapshot 7. |
| U9 | 3 | Probe captures report zero serious violations and page overflow. Underlined links, text labels, and arrows carry meaning independently of hue. Metrics report two small targets on each entity view and one moderate region finding per story. |
| U10 | 3 | Each story has zero measured phone overflow and the complete action link fits the width. In the initial workflow phone capture the expanded direction statement continues below the fold. |
| J1 | 3 | Warm backgrounds, the blue node accent, and the distinct dark scheme give the maps an identity. The large unused area below the single relationship makes desktop views feel sparse. |
| J2 | 3 | Peer activation and Back succeed on both recorded devices. The incoming mobile peer gains a tinted treatment in action-return-mobile; that fill resembles the focus card immediately above it. |
| J3 | 2 | “1 of 1 visible connection shown” conveys completeness, and the named return link records the reader's previous stop. The count sits apart from the relationship and the prior path disappears below the header as the reader explores on phone. |
| J4 | 3 | “Find a connection,” “Browse records,” and the return link describe concrete actions. “1 of 1 visible connection shown” and the generated “Git hub app installation” title are less natural than those controls. |

## Ranked findings

| ID | Dimension | Severity | Evidence | Recommendation |
|---|---|---:|---|---|
| A1 | U1, U10 | 2 | On workflow mobile the empty incoming section precedes the only peer. The full direction statement needs a short scroll. | Compact zero-count directions on phones so the action and statement sit together earlier. |
| A2 | U9 | 2 | Metrics identify two small targets on each of the two entity maps and a moderate region issue on all three pages. | Locate the flagged elements, enlarge their hit areas and put excluded content within an appropriate landmark. |
| A3 | U2, J4 | 2 | Installation heading, catalog selection and cardinality sentence all split “Git hub.” | Supply the display name “GitHub App installation” in each location. |
| A4 | U6, J2 | 1 | On the action-return phone capture, the highlighted incoming peer and focus card have the same blue fill. | Reserve the heavy left accent and tinted fill for the selected entity, and give peer interaction a distinct outline. |

## Ranked joy opportunities

1. Use the available space above a single-peer map to phrase the connection as an answer. Let the named peer double as the next step.
2. Carry a subtle, reduced-motion-aware focus cue from the activated peer to the new heading so the pivot feels continuous.
3. Give the installation reader the concise line “Each installation can target multiple repositories” beside the destination. Keep the exact declaration identifier directly available.
