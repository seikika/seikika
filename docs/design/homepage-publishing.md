# Publishing the Seikika homepage

*Status:* Publication criteria in use for the homepage redesign.

A first-time visitor should be able to say what Seikika does, decide whether it fits a task, and inspect a result before installing anything. This standard applies to the public project homepage in the maintainer SDLC. It covers how Seikika presents the CLI and developer portal.

## Founding principle: Show, don’t tell

Lead Seikika product marketing with something the reader can inspect. When a capability claim matters to adoption, put a concrete example beside it. Use a command with its observable result, a configuration excerpt, a real screenshot that shows the deciding detail, or a linked report or demo. Choose the smallest example that helps the reader understand what they can do with Seikika.

Name the source and context. Label fixtures and snapshots, and link the replay, report or guide when available. The homepage lifecycle walkthroughs put this into practice with a scorecard excerpt, CLI commands and catalog snapshots at the point where each stage is explained.

## What carries over from the docs

The writing, package and connector standards already require a specific reader, an observable decision, and evidence with known limits. Keep those requirements. Directory coverage, full settings, shell prerequisites and interface contracts belong on the pages that own them. The homepage earns the click to those pages by making the product legible and worth evaluating.

## Acceptance criteria

| Visitor task | Pass evidence | Review method |
| --- | --- | --- |
| Understand the product | The first screen names the product form, the team problem and how Seikika helps. The reader can explain what the baseline compares. | Ask a reviewer unfamiliar with the draft to paraphrase after one pass. Flag any claim that implies built-in scanning or an automatic verdict where judgment is required. |
| Choose a route | A primary action leads to the repository quickstart. An equally discoverable evidence link leads to Seikika's own report. The shared catalog has its own path. Docs and GitHub are directly reachable. | Follow all local actions from a production preview. Confirm the destination delivers the action promised in the label. |
| Inspect a result | Pair each material capability claim with an inspectable example where the claim appears. Identify practice, fixture and published evidence. | Find the example next to the claim, compare it with the source and verify that it helps the reader make the stated decision. Require a receipt for quantitative or comparative claims. |
| Decide whether to adopt | Show how existing checks fit, the local entry point, and what the portal adds. Keep a route to the project charter's audit-first approach. | Check each claim against a guide or implementation. Ask whether a team keeping its existing tools can understand the adoption path. |
| Recognize the project | Use the approved mark, palette, typescale, spacing and motion rules. Keep the brand illustration subordinate to the claim and its evidence. | Review the mark at favicon size and compare desktop and mobile composition. Verify visual examples have text equivalents. |
| Read and navigate | Keyboard access, responsive layout, sufficient contrast, reduced-motion support and meaningful links. Main information works without JavaScript. | Independently check a production build in Chromium at desktop, 390px and 320px, plus keyboard use and reduced motion. Run automated accessibility checks and inspect the result by hand. |

For a material revision, write the claim, audience, evidence and action before layout. Ask an independent reviewer to challenge the concept, revise it, and check the rendered site against the table. Record observed failures and their disposition with the change. Re-run the existing docs build and check that the homepage remains part of the site's search and metadata pipeline.

## Sources

- [Public docs writing guidance](../../npm/site/src/content/docs/maintainers/writing.md)
- [Package publication standard](package-field-guides.md) and [connector publication standard](connector-field-guides.md)
- [Market and design research](homepage-brand.md)
- [Nielsen Norman Group research on homepage summaries and organization information](https://www.nngroup.com/articles/about-us-information-on-websites/)
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
