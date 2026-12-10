# Catalog maps reader walkthrough

Evidence references below use the visible story name and viewport. “Workflow phone”, for example, refers to pages-catalog-maps--workflow-relationships-mobile-light.png.

## Tasks

| Task | Outcome | Steps and answer | Biggest obstacle |
|---|---|---|---|
| T1 | Success | From the supplied installation schema landing, 0 clicks or scrolls on desktop. The selected kind shows GitHubAppInstallation. The outgoing Repository card reads “Git hub app installation → installedOn → Repository” and “Many targets allowed per Git hub app installation.” One installation may point to multiple repositories. | The generated title splits GitHub into “Git hub”. The exact identifier below resolves it. |
| T2 | Success | 0 clicks or scrolls on the desktop workflow. Follow the arrow from Claude Code PR Review through usesAction to the underlined auth0/auth0-ai-pr-analyzer-gh-action. The peer sits under Outgoing 1. | The exact action name wraps onto a second line on desktop. Both lines remain legible. |
| T3 | Success | Static action and workflow maps identify opposite ends of the same incoming/outgoing relationship. After the pivot, action-return-desktop.png and action-return-mobile.png show “Return to Claude Code PR Review.” Both walk JSON files record one activation to reach the named action, its incoming workflow link, and one browser Back to restore the original workflow heading and exact URL. | A direct action landing lacks the named Return link. Its incoming workflow link still identifies a way back. The evidence verifies browser Back and presence of the named link. Activation of the named Return link was not recorded. |
| T4 | Success | At 390 px, 0 taps or scrolls to identify the peer, direction, and control. Workflow phone shows the entire underlined action name with a chevron under Outgoing 1, plus “Uses action”; the visible start of the path reads “Claude Code PR Review → usesAction →”. One short vertical scroll reveals the full repeated path together (workflow-link-mobile.png). One tap follows the action (walk-mobile.json). | The empty incoming section consumes space above the populated one. The final line of the repeated path is below the initial fold. |

## Scores

| Dimension | Score | Rendered evidence |
|---|---:|---|
| U1 | 3 | Workflow desktop makes the answer a single connected pair. The search field precedes even a single relationship and on workflow phone the useful peer sits near the bottom of the first viewport. |
| U2 | 3 | “Uses action” accompanies usesAction. The installation card explains multiplicity in words. “Git hub app installation” in the schema title and sidebar mis-capitalizes the product name. |
| U3 | 4 | Installation desktop prints the cardinality in the target card. Workflow and action maps put direction, edge type, peer and visible counts alongside the relevant nodes. The phone cards repeat the full path for the stacked layout. |
| U4 | 3 | Dark workflow desktop shows an outlined and tinted focus node, an arrow label and a strongly underlined peer. Workflow phone places the empty incoming section ahead of the outgoing answer. |
| U5 | 4 | Workflow desktop's arrow points from the focused workflow toward the action. Action-return desktop's arrow points from the workflow into the focused action. The schema distinguishes one declaration from many permissible targets. |
| U6 | 3 | Workflow and action share focus, link, count and direction treatments across both themes. Installation desktop uses a lighter thin line and an embedded arrow sentence in place of the directly labeled arrow and uses “Selected kind” for focus. |
| U7 | 4 | The breadcrumb identifies the entity and kind. The action-return captures retain the named originating workflow. Both walk records restore the same original URL using browser Back. |
| U8 | 3 | The schema explicitly says “No incoming declaration shown.” Entity maps qualify zero with “None visible.” Reference Portal's “no data collected yet” header alongside three entities and a visible declaration leaves the scope of “data” ambiguous. |
| U9 | 3 | Direction labels, words and arrows supplement color. Probe captures report zero overflow and no axe entries in both themes. metrics.json records zero serious nodes, one moderate region node per story and two small targets on each entity story. |
| U10 | 3 | Metrics show zero mobile overflow. The full action name and control fit on workflow phone, but the empty section pushes the complete edge sentence below the first fold. The top navigation also ends in a partially visible next tab. |
| J1 | 3 | The near-black header, cream canvas, restrained blue emphasis and fine linking arrow give the desktop maps a recognizable composition. The stacked phone version loses some of that visual relationship. |
| J2 | 3 | The visible peer chevron, changed heading and origin-specific return link acknowledge the pivot. The recorded browser round trip works on both sizes. Repeating the entire path in the accessible peer link name makes the action verbose (walk JSON names). |
| J3 | 2 | “1 of 1 visible connection shown” communicates completeness and the Return link preserves a small amount of journey history. The count is separated from the actual pair on desktop and reads as filter status. |
| J4 | 3 | “Find a connection” and “Return to Claude Code PR Review” are specific and direct. “1 of 1 visible connection shown” and the generated installation title read less naturally. |

## Ranked findings

| ID | Dimension | Severity | Evidence | Recommendation |
|---|---|---:|---|---|
| B1 | U1/U10 | 2 | On workflow phone, “Incoming 0” and “None visible” occupy the space between the focus and the action. Installation phone similarly displays the empty incoming area before its cardinality. | On narrow screens, condense an empty side to one line so the complete relationship is easier to see. |
| B2 | U9 | 2 | Entity story metrics count two small interactive targets per page. The audit also records a moderate region issue on each story. | Identify and enlarge the reported targets to at least 24 px and provide a landmark for the flagged content. |
| B3 | U8 | 2 | Installation desktop and phone show “no data collected yet” beside a catalog containing three entities. | Name the collection that is empty in the header so readers can tell what information is missing. |
| B4 | U2 | 2 | The schema repeats “Git hub app installation” in the title, focus node, relationship and sidebar. | Preserve brand capitalization in the display name “GitHub app installation.” |
| B5 | J2 | 2 | The link name in both walks concatenates the peer, type, portal and full path, repeating the long action name. | Give the link a concise destination name and expose the path as adjacent descriptive text. |
| B6 | J4 | 1 | Both entity maps use “1 of 1 visible connection shown” for an unfiltered single connection. | Say “1 connection” in that state and show the subset count when a filter is active. |

## Three opportunities for joy

1. In the focus summary, name the completed discovery in one line, for example “This workflow uses one action.” This would also surface the result earlier on phones.
2. On a pivot, briefly emphasize the relationship just followed to help readers recognize their origin when incoming and outgoing positions change. Preserve the static cue for reduced motion.
3. Give the schema cardinality a concrete, readable sentence, “One installation can point to several repositories.” This turns the technical declaration into an immediate answer.
