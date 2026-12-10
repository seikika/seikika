# Independent baseline walkthrough A

Evidence keys refer to the supplied PNGs prefixed pages-catalog-maps--. I = installation-schema, W = workflow-relationships, A = action-relationships. D = desktop-light, F = desktop-light-full, M = mobile-light, MD = mobile-dark. Metrics come from metrics.json. Scroll distances below are approximate desktop viewport heights. Desktop and mobile walk JSONs record action activation and browser Back. workflow-link-desktop/mobile.png capture the scrolled destination link.

## Task results

| Task | Outcome | Steps and evidence | Biggest obstacle |
|---|---|---|---|
| 1. Determine installation schema | Fail | 0 clicks, 0 scrolls. I-D and I-MD identify GitHubAppInstallation and one installation record. Repository appears as a separate desktop nav entry. Neither view gives the installedOn declaration or its allowed number of targets. | The inventory count describes instances. A reader cannot infer per-source cardinality from it. |
| 2. Identify the workflow dependency | Success with effort | 0 clicks, roughly 5 screenfuls down. W-F ends with “Uses action” linked to auth0/auth0-ai-pr-analyzer-gh-action. The workflow is the source of usesAction and the action is the target. | “How does it relate to the rest?” lists only a campaign. The reader must keep searching to the last field. |
| 3. Follow the dependency and return | Success with effort | Scroll to the final workflow field and activate the named action once. On the action, scroll to Related entities. Both action-return captures show “Incoming”, “Uses action (1)” and the link “Claude Code PR Review”. Both walks verify its destination and one browser Back action restores the original workflow URL. | The two ends of the same edge are in different sections and both require scrolling. |
| 4. Identify and open the action on a phone | Success with effort | Scroll to the last field (scroll count unrecorded). workflow-link-mobile.png shows “Uses action” and the complete underlined auth0/auth0-ai-pr-analyzer-gh-action across four lines. One activation reaches the action according to walk-mobile.json. Metrics show 0 px mobile overflow. | No opening-view cue leads to the field, which follows a lengthy diagnostics section. |

## Rubric scores

| Dimension | Score /4 | Evidence |
|---|---:|---|
| U1 Answer first | 1 | I-D leads with an instance card. W-D leads with scorecards, and A-D exposes a count of using workflows without their identities. |
| U2 Reader's language | 3 | W-D defines Workflow in a sentence and uses “Claude Code PR Review.” I-D splits GitHub into “Git hub” and prints “1 git hub app installations.” |
| U3 Recognition | 2 | A-F groups the named peer under Incoming and the verb. W-F separates the current workflow and the final peer row by several screens. |
| U4 Hierarchy | 2 | W-F has readable question headings, but the relationship heading leads to a campaign while the action appears below Every Field. |
| U5 Data integrity | 2 | A-D counts one using workflow, consistent with A-F's single incoming link. I-D states instance counts but supplies no evidence of schema multiplicity. |
| U6 Consistency | 2 | Links share underlines throughout W-F/A-F. The two ends of the same edge appear in entirely different sections. |
| U7 Wayfinding | 2 | Both walks verify the outgoing activation, incoming workflow link and restoration of the original workflow URL via Back. Scrolled captures place the outgoing and incoming links in different sections below the fold. |
| U8 Honest states | 3 | W-F explicitly attributes unconfirmed reliability to three skipped checks. I-D explains the absence of scorecards, but gives no indication whether relationship declarations are available. |
| U9 Accessibility | 3 | Metrics show zero serious axe nodes, one moderate region finding on each page and one small target apiece on W/A. Links have underlines in A-F/W-F. Keyboard and focus behavior are unverified. |
| U10 Density/responsiveness | 2 | All views have zero mobile overflow. workflow-link-mobile.png shows a complete wrapping peer, but W-M gives no way to jump to it at the end of Every Field. |
| J1 First impression | 3 | I-D and A-MD use a distinct portal mark, restrained palette and readable headers. Equal-weight nested cards in A-F flatten the relationship section. |
| J2 Feel of use | 2 | Both walks confirm activation and reversible browser history. The mobile link breaks an owner name midword, and the traces do not establish focus or hover feedback. |
| J3 Progress and pride | 2 | W-D gives the workflow credit for Bronze in CI speed and W-F explains what would confirm reliability. Nothing acknowledges how many relationships the reader can explore from the workflow. |
| J4 Voice | 3 | W-F asks “How does it relate to the rest?” and explains missing checks in plain language. I-D's “Git hub app installation” and pluralization undermine polish. |

## Ranked findings

| Rank | Dimension | Severity | Evidence | Recommendation |
|---|---|---:|---|---|
| 1 | U5/U1 | 4 | I-D/I-MD give one example installation and no declared target or cardinality. | Show source kind, relation, target kind and declared per-source multiplicity together in the installation catalog. |
| 2 | U10/U7 | 3 | W-M supplies no visible action name or pivot, and workflow-link-mobile.png shows the link below a lengthy diagnostics field. | Put a wrapping peer link and plain-language direction near the mobile opening view. |
| 3 | U4/U7 | 3 | W-F places its outgoing link last in Every Field. Both action-return captures place the inverse inside Related entities. | Give the relationship a common location on both views and link to it near each entity title. |
| 4 | U9 | 2 | Metrics report a small target on both detail views and one moderate region issue per page. | Inspect the reported elements, enlarge the small targets and identify the unlandmarked region. |
| 5 | U2 | 1 | I-D prints “1 git hub app installations.” | Preserve the GitHub brand and inflect the entity count. |

## Ranked joy opportunities

1. Let readers recognize the same connection immediately on either detail page through a compact sentence naming both endpoints and the direction.
2. On arrival from a linked entity, briefly emphasize the incoming row and preserve a visible return link.
3. Give declared multiplicity a concrete gloss beside the schema so the operator can answer in everyday language.
