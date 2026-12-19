# Branded report polish

Three independent reviewers preferred the implemented mobile and print treatment to the released
baseline. The review covered the shared report shell, within the maintainer SDLC. It did not score
the rest of the report or recruit human readers. [Audit rubric](https://github.com/seikika/seikika/blob/ea86fc8e/plugins/seikika-operator/skills/design-audit/references/rubric.md)

## Reader tasks

| Reader and task | Evidence that counts as success |
| --- | --- |
| Platform operator, at 320 px | Identify the organization and the current view. Find Scorecards and Assessments without inferring a horizontal scroll. |
| Standards maintainer, on the Seikika reference portal | Find the separate meta-standard destinations and their counts. |
| Reader with the GitHub report printed to A4 | Identify the report and read the exact Repository and Doc level counts. |

## Concept choice

The concept panel compared the released screen against an arrow-controlled tab strip, a Views
sheet, and wrapped tabs. Two reviewers chose wrap for direct access to Scorecards and Assessments.
One chose the sheet for its grouped labels and counts. The arrow still left destination labels
partly out of view. Wrapping all tabs on Seikika's dense reference produced a 357 px rail at 320 px.
The final version keeps ordinary destinations wrapped and reuses the Meta-standards disclosure
for that group. The compact logo and title protect the space above the navigation.

The print concept established a hierarchy for identity, content, and written level counts. The
panel caught an illustrative distribution that differed from the release. The revised artboard
uses the snapshot's observed counts. The implementation applies print styles to the same report
content and score distributions that render on screen.

## Independent rendered recheck

A fresh three-agent panel received two unnamed packets. Each had 320 px OpenFGA, Seikika for
Seikika, and GitHub views, an A4 capture, and navigation measurements. The panel scored the nine
dimensions implicated by the change. A screenshot can show a focus cue. The separate keyboard
checks exercised the corresponding action.

Scores are ordered U3, U4, U5, U6, U7, U9, U10, J1, J2.

| Reviewer | Released baseline | Implemented version |
| --- | --- | --- |
| A | 2, 2, 2, 2, 2, 2, 2, 3, 0 | 3, 3, 3, 3, 3, 3, 3, 3, 2 |
| B | 2, 2, 2, 2, 1, 2, 2, 2, 0 | 3, 3, 3, 3, 3, 3, 3, 3, 2 |
| C | 2, 2, 2, 2, 1, 2, 2, 2, 0 | 3, 3, 4, 3, 3, 3, 3, 3, 2 |
| Median | 2, 2, 2, 2, 1, 2, 2, 2, 0 | 3, 3, 3, 3, 3, 3, 3, 3, 2 |

All three could identify the organization and selected Overview with either version. In the
baseline, five of seven OpenFGA tabs and twelve of fourteen Seikika tabs were clipped at 320 px.
The implemented state exposed Scorecards and Assessments immediately and the meta-standard views
after one disclosure. The expanded rail still takes substantial vertical space. The panel rated
that density cost severity 2 and found no severity 3 or 4 issue in the implemented slice.

A4 retained the exact Repository levels (1 none, 1 bronze, 2 silver) and Doc levels (1 none,
1 bronze). The updated A4 capture also retained the colored segments and markers with browser
print backgrounds off. The report name remained visible and the screen navigation, collection
search and view switch were absent. The panel reviewed the first page. The export had three pages.
The final pagination check kept the status heading and its explanation together on page two.

## Browser evidence

- At 320 px the GitHub masthead measured 107 px, down from 158 px in the released view.
  Stripe, Spotify, GitHub and the project-owned Seikika symbol all rendered at that width.
- Eight focused desktop and mobile renders across the two reference portals had no serious or
  critical axe violations, script errors, or horizontal page overflow. Visible mobile tabs fit
  inside the rail, with at least 40 px height. The dense Seikika rail measured 269 px before opening
  Meta-standards. The OpenFGA rail measured 181 px.
- Local Chromium opened Scorecards and Assessments at 320 px on both reference portals. Home
  returned to Overview. Enter opened and closed the Meta-standards group. The production branding
  probe also checks the published report workflow with the approved logos and print level counts.
  [Production probe](../../npm/report-ui/scripts/branding.mjs) · [Storybook probe](../../npm/report-ui/scripts/probe.mjs)
- The Pages check caught the scorecard’s “Filter entities” shortcut below the first screen. The
  shortcut appears in the header on scorecard entity pages. Standalone scorecard views place the
  in-page links before the status. Both omit these controls in print. The published smoke test
  checks shortcut visibility on entry at 320 and 390 px and focus on Entities after activation.
  [Published UI smoke test](../../npm/report-ui/scripts/smoke.mjs)
