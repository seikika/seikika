# Storybook for design review

*Status:* Maintainer SDLC standard and initial portal review map, 2026-11-29.

**About:** the box. This standard makes the rendered UI and its review evidence findable; Storybook and its browser tests remain independently runnable tools.

A designer should be able to start with a reader's task, compare consequential states, open the actual interactive implementation, and identify what is missing. A Storybook that builds and has stories is necessary but does not establish any of those things. The existing `storybook-catalog` package checks configuration and delivery; `maintainer-storybook-review` checks that this repository declares a review audience, purpose, evidence and limits. Its score is **not** a usability verdict.

## Review standard

| Question | Evidence to inspect | What a declaration or automated check cannot establish |
|---|---|---|
| Who is trying to do what? | Review-map journey title, reader task, scenario notes | Whether the task is important to actual users |
| Can the reviewer find and compare the design? | The review map and links to interactive stories; the built-index check | Whether navigation is understandable without prior knowledge |
| Are relevant states and transitions represented? | Populated, empty, restricted, unauthenticated and unavailable examples where applicable; real interactions and consequences | Whether every relevant scenario has been identified, or the story truly depicts its label |
| Does it hold at different sizes and for different people? | Desktop and mobile, light and dark, keyboard and screen-reader review; automated story probes | Automated axe checks do not replace manual accessibility or usability testing |
| What does the evidence leave open? | Fixture provenance, simulated behavior and an explicit gap list | A passing build, link check or fixture is not evidence from a real user |

Reviewers should try a complete task rather than only inspect a static frame. Check meaningful content lengths, focus, responsive behavior, error recovery and permission differences. A reviewer should be able to say which scenario was inspected and which remain missing. Choose states that matter to the surface; do not require a fictitious error state merely to satisfy a generic checklist.

## Current scope and gaps

The **Start here / Review Map** story groups the portal's existing stories into service discovery, standards progress, access or availability, and assessment evidence. It includes Seikika for Seikika and OpenFGA fixtures, and a simulated action preview and dispatch. These are local fixtures, not production data. Open the linked story to interact with it; the embedded previews are visual orientation, not the interactive test surface.

The map is an initial review set, not a full product inventory. In particular, real approval decisions, side-by-side responsive comparisons and representative research with real readers remain open. Individual stories may cover additional states outside the map. A future review should compare the map against the live product and add or explicitly defer missing journeys.

## Executable evidence and limits

- `npm/report-ui/scripts/review-map.mjs` checks that each declared scenario has a title, context and state, that the selected portal states are represented, and that its ID resolves to a built story. `npm/report-ui/scripts/review-map.test.mjs` exercises valid, missing, duplicate and incomplete declarations.
- `pnpm storybook:probe` runs this check against the built index and probes rendered stories at desktop and mobile sizes, light and dark. It checks script errors, severe automated axe findings and page overflow. It does not judge the meaning of a story or certify accessibility.
- The `.seikika/storybook/review.yaml` declaration is scored by `maintainer-storybook-review`; its `ready` result only means the declaration and evidence paths are present. The `storybook-review-quality` rubric asks an independent reviewer to judge navigation, task and state coverage, responsive and accessibility evidence, and honesty of limitations. The review hash covers the declaration and its listed guide, map, checker and story sources; product changes outside that list can still invalidate a review. A rubric is not a completed assessment.
- Design judgment follows [design-audit.md](design-audit.md); real-reader research remains necessary to establish whether the product works for its audience.

## Sources

- [Figma: Why you should care about design context](https://www.figma.com/blog/why-you-should-care-about-design-context/) — annotations, conditional states and responsive intent.
- [Figma: UX validation](https://www.figma.com/resource-library/ux-validation/) — realistic data, user states, transitions and responsive behavior.
- [Storybook: Structuring your Storybook](https://storybook.js.org/blog/structuring-your-storybook) — overview, navigation, feature states and recipes.
- [Storybook: Accessibility tests](https://storybook.js.org/docs/writing-tests/accessibility-testing) — automated checks and their limits.
- [GOV.UK Design System: Develop a component or pattern](https://design-system.service.gov.uk/community/develop-a-component-or-pattern/) — start from existing examples and test realistic patterns with people.
