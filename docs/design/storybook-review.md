# Storybook for design review

*Status:* Maintainer SDLC standard and initial portal review map, 2026-11-29.

**About:** the box. This standard makes the rendered UI and its review evidence findable; Storybook and its browser tests remain independently runnable tools.

Use the [UX design workflow](../../verification/product/design/README.md) to move from these review materials to a rendered task, its usability and delight judgments and a reproducible decision.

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

The **Start here / Review Map** story groups the portal's existing stories into ten journeys: finding an entity, reviewing a standard, access and availability, assessments, responsibility across teams, starting without a score, inspecting one standard, comparing publications, notifications, and deciding on a request. It includes Seikika for Seikika and OpenFGA fixtures, a simulated action preview and dispatch, and the ways a request ends. These are local fixtures, not production data. Open the linked story to interact with it; the embedded previews are visual orientation, not the interactive test surface.

The docs site's interactive pages are outside this Storybook: the report's packages may not import the site. They are tested on the built site instead ([frontend.md](./frontend.md#interactive-docs-pages), [D01M93JVAV12TTB7CKM6G1D0P96](../decisions/D01M93JVAV12TTB7CKM6G1D0P96.md)).

The map is an initial review set, not a full product inventory. In particular, representative research with real readers remains open. Approval stories answer from fixtures. `examples/create-service/acceptance.mjs --browser` approves a request in a running portal. The assessment comparison story shows interactive wide and narrow frames; the wide frame is constrained on smaller screens and neither frame emulates device hardware. Individual stories may cover additional states outside the map. Two surfaces have no story yet: the hosted GitHub Actions page, and the logs and pods of a workload. No browser check reads their content either. A future review should compare the map against the live product and add or explicitly defer missing journeys.

## Journey coverage and next review

This inventory compares the review map with the hosted portal and published report surfaces. “Covered” means a reviewer can open the listed examples, not that every production variation is represented or validated with readers.

| Reader task | Current review coverage | Gap or boundary |
|---|---|---|
| Find a service and understand its owner | Home, search, no results, entity, redacted entity, tool panels, a documentation page and tech radar | Verify discovery and ownership language with service owners; relationship navigation also has a separate story. |
| Understand standards and progress | Report overview and scorecard, campaign, independent portal fixture | Review dense or long content with real readers and follow a failure to its source. |
| Request a review | Inputs, preview, simulated dispatch, pending, preview error and an unconfirmed submission | The examples do not reach a real approver. |
| Decide on a request and follow it | Approve or reject, history, proposed change, cancelling, and requests that were verified, unverified, rejected, cancelled, failed or timed out | Approving, rejecting and cancelling complete against a fixture. Review the wording with people who approve requests. |
| Act on what waits | Home with approvals and incidents, inbox, settings, announcements, empty and unavailable | Messages come from fixtures; the acceptance scripts send real ones. |
| Trace responsibility across teams | Declared relationships, workflow dependency, federated source, restricted viewer | Review with the owners of more than one portal. |
| Start without a score | Empty run, unmeasured comparison, commands and packages | Watch a new operator start from nothing. |
| Inspect one standard | Definition, results, missing review, quality of the scorecard | Ask a maintainer to explain the difference between a standard and its own rating. |
| Compare two publications | Practices, sources, evidence of both, stale link | Two fixture publications stand in for real ones. |
| Understand access and availability | Public, sign-in, restricted, unavailable, operator failure and recovery | Examples are controlled states; review actual permission differences with operators. |
| Investigate an assessment | Runs, detail, recorded review, rubric, failed review, no runs and missing link | Review the complete task with readers; the failed review is a fixture and its cited paths are snapshot evidence. |

### Reader study protocol

Recruit readers who maintain a service or review standards; do not use the implementer as the only participant. Start on the assessment runs page without explaining the interface. Ask each participant to find a failed assessment or review, explain which criterion failed and why, find the recorded evidence, and say what they would do next. Repeat a missing-link or no-runs scenario and, where relevant, a narrow viewport. Ask them to think aloud, but avoid prompting with control names. Record the scenario, viewport, actions, misunderstandings, whether they completed the task unaided, and participant feedback; avoid collecting sensitive data. Separate observations from proposed fixes and check whether a fix resolves the observed problem in a subsequent session.

No representative-reader sessions have been conducted for this iteration. The fixture and automated interactions establish that the task can be exercised, not that readers understand or complete it.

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
