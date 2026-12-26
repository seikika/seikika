# Should this task get a page?

*Status:* Implemented in the maintainer portal.

**About:** Review the report and hosted portal together. Before adding a destination, try the task on its nearest existing alternative. Record what a reader could not accomplish there. Prefer refining that experience when the task and evidence are the same.

## Declare intent where the task is implemented

Use a JSDoc block above a top-level statement in TypeScript or inside a Vue script. These tags are our convention. The first sentence describes the outcome. For example, [the software guide](../../npm/report-ui/src/views/SoftwareGuide.vue) starts from a question.

```ts
/**
 * Follow a question from a document to the relevant parts of an unfamiliar codebase.
 * @pageId overview.guide
 * @audience contributor
 * @task locate-implementation
 * @alternative catalog - The catalog starts with a known record or type.
 */
```

Add `@entry` when readers start from the page ([below](#review-a-page-in-our-own-portal)). The ID comes from the router inventory. Give each distinct destination its own block even when several share a component. Use the exact space-dash-space separator after the alternative ID. The alternative must be a different, discovered destination. If explaining the distinction is difficult, try one page with both entry points before expanding navigation.

## Inspect the inventory

From the checkout root with the workspace dependencies installed, run

```sh
node npm/report-ui/scripts/page-inventory.mjs
seikika test .seikika
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json -o web --out /tmp/seikika-pages
```

The first command prints observations, including unmatched declarations. The second checks fixture outcomes. In the live report open **Catalog → Application page** or **Scorecards → Page intent and review readiness**. Follow the alternative relation to compare tasks. Inspect examples against the built Storybook index before relying on them.

| Highest level | Evidence required in addition to earlier levels | Next review |
| --- | --- | --- |
| None | At least one declaration check failed | Fix missing, duplicate, obsolete or incomplete intent. |
| Declared | One matching destination, audience, task, outcome and explained alternative | Open both routes with realistic data. Find the smallest useful example. |
| Illustrated | A Storybook example enters this destination directly | Check that the example belongs in a review journey. |
| Mapped | A direct example is in the review map | Observe the reader completing the task, including recovery on a small screen. |

Only the three declaration rules implement the [portable requirement](../../standards/page-intent.yaml). New pages must reach declared. Normal baseline protection also detects lost evidence. Read the [companion](../../standards/page-intent.guide.yaml) for how to handle unknown evidence. A mapped example can still be unusable. A browser test can exercise a page without a matching story. Keep the independent [design review](../../standards/design-panel.guide.yaml) for consistency, usefulness and quality.

## Review a page in our own portal

Mark a page with `@entry` when readers start from it. Two things then hold it to what we learned from
[comparing our pages with Backstage's](../audits/portal-and-backstage-2026-12-26.md).

| Question | Answered by | When it fails |
| --- | --- | --- |
| Does it open in time, fit a phone and lead somewhere, with this repository's real records? | `mise run acceptance:self-pages`, in a browser, in CI | The build fails |
| Is it good to use? | The [`page-experience` rubric](../../.seikika/standards/pages.yaml), answered by someone who did not build the page | The **Page experience, reviewed by agents** scorecard shows it. It advises and does not gate |

Storybook cannot replace either. Its data is invented, so its names are short, its lists small and its
sources always read. Pages that passed there took over a minute to open in this portal, named an owner
without a page, listed 5 of a team's 106 things and were too wide for a phone.

To review a page:

```sh
scripts/self-portal.sh serve --quick          # leaves out the jobs that test, lint and measure coverage
scripts/self-portal.sh brief page:catalog
seikika assess check .seikika
```

Open the page while the portal is still reading its sources, and again when it has finished. Do the page's
task at 1280 and 390 CSS pixels, with a pointer and with the keyboard alone. When a review finds a fault that
a program could have found, add it to [the browser check](../../scripts/ui-self-portal.cjs) and add the
name, size or gap that caused it to a story, so that the next change meets it before a reviewer does.

A review goes stale when the file that declares the page changes, or one it imports from beside it. A change
further away, such as a shared style, does not make it stale. The browser check covers those.

## Counting boundaries

Count one pattern for a parameterized path. Count query-selected tasks separately, including the single-project and federation software guides, which share an address. Count the [standard views](../../npm/report-ui/src/lib/standard-panel.ts) for both scorecards and rules. Results is the default address. Definition and Quality support separate tasks even though both reuse the same page. Exclude layout switches, filters, aliases, individual record IDs, marketing pages and the documentation site.

[Discovery](../../npm/report-ui/scripts/page-discovery.mjs) reads the static report parser, hosted extra views, literal view comparisons and selected task parameters. It cannot infer the intent of arbitrary dynamic dispatch. When changing these conventions, update the collector and add a case to the [tests](../../npm/report-ui/scripts/page-inventory.test.mjs) before relying on the score. The tests also check the addresses emitted by the static publisher against real fixtures.

[Example matching](../../npm/report-ui/scripts/page-stories.mjs) reads static entry routes in the shared report and portal story helpers. Dynamically constructed stories, data-dependent rendering and steps after navigation need separate inspection. One matching story says nothing about coverage of other states or whether anyone completed the task.

## Fresh reader check

An independent reader applied the companion to the software guide, catalog and federation guide. They challenged the phrase “same route” after finding that two guides share an address. The uniqueness rule applies to a destination ID. Both IDs are legitimate when their readers have different tasks.

The reader also reproduced a federation example being credited to the project guide. On a shared address, put `/** @pageId federation.guide */` or `/** @pageId overview.guide */` directly above the story export. An ambiguous example without a selection earns neither page credit. An unrelated ID is an error. Verify that the fixture really opens the selected experience.

## Sources

- [Report routes](../../npm/report-ui/src/lib/routes.ts) and [hosted portal](../../npm/ui/src/components/PortalApp.vue)
- [Evidence collector](../../npm/report-ui/scripts/page-inventory.mjs) and [scorecard](../../.seikika/standards/pages.yaml)
- [Journey map](../../npm/report-ui/stories/review-map.json) and [fixture expectations](../../.seikika/tests/standards.test.yaml)
