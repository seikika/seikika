---
date: 2027-01-01
---

# Public documentation editorial audit

The [editorial library](2027-01-01-editorial-library.md) informed this pass. The starting point was the working tree at `c388ab54` with the guide and three pilot edits already present. The inventory compares against that working tree so a pilot does not count twice.

## What changed

The first pass counted headings, examples, long paragraphs and questions and located shared sources. The public site came first because an introduction sets expectations for the whole task. Next came procedures where a wrong answer could affect a release or access, then repeated explanations in the connector and package directories. A second pass compared worked examples with their reported outcomes and looked for lost links, commands, technical terms and unexplained dates.

- Of 261 pages in `npm/site/src/content/docs`, 213 changed directly in this pass. Another 17 take their introduction from [connector profiles](../../npm/site/src/data/connectors.ts) and 25 use the [package parameters component](../../npm/site/src/components/PackageParameters.astro). The guide and three reviewed pilots kept their earlier edits. Two attributed blog posts kept their original accounts.
- The [homepage](../../npm/site/src/components/HomePage.astro) connects review and audits to the catalog and self-service actions. The sandbox and federation tools now tell readers what to try and what to watch for. Astro also loads five walkthroughs from `examples/*/story.md`. All five changed.
- The wider inventory covers 625 sources including the public pages, walkthroughs, components, profiles, routes, READMEs and maintainer documents. This pass changed 304 of those files, including 67 READMEs and nine maintainer documents. The remaining internal files received a screen for editorial issues. Design history, decision records, saved assessments, fixture data and generated output stayed outside the rewrite.
- The audit TSV records the source and disposition separately. Counts of long prose paragraphs help locate passages worth reading. Technical explanations can take as much space as the task requires. For instance, the DX walkthrough now explains direct database access and the alternative with a separate write service in different paragraphs.

## What caught mistakes

The Port fixture has two services called billing. The missing team belongs to a third service, `team/ledger`. Comparing the lead with the reported catalog ID caught an early draft that attached the finding to billing. The GitHub walkthrough named Workspace where the [manifest](../../examples/github-org-federation/seikika.yaml) declares Federation. The revised guide names the connector that does the work.

The Markdown comparison checked that every prior fenced block, heading and inline link target remained in its file. The Next build produced 293 pages. Checking the rendered documentation routes, walkthroughs and interactive guides found 16 links that name scenarios instead of static anchors. The federation playground reads those names from the URL fragment. This check did not visit external destinations.

With the local 0.20.0 CLI, all 261 saved site-page checks reached gold. Both compiled copies of the writing guidance matched the recipe. Vale 3.32.0 reported no errors, warnings or suggestions in 574 files. The data guide and explainer tests passed.

The 25 package test directories plus the reference portal, Port federation and GitHub organization examples passed 363 fixture tests. The reference portal also passed its OpenFGA tests. The service catalog and Backstage federation examples declare no tests in those manifests. Both produced offline HTML reports. This exercise used the checkout, without repeating every release-specific procedure or calling live providers.

Chromium checked the Next build at 390 and 1280 pixels on the homepage, editorial guide, federation guide, recovery, restricted fields, standards, compiled skills, Grafana, Port, shell and DX walkthrough. The expected passages rendered, document widths fit and local fragment links resolved on these pages. Keyboard and assistive technology testing remain outside this check.

## What still needs judgment

The writing briefs for [standards](../../npm/site/src/content/docs/operators/standards.md), [compiled skills](../../npm/site/src/content/docs/operators/compiled-skills.md) and [Grafana](../../npm/site/src/content/docs/connectors/grafana/example.md) show stale reviews. The campaign still distinguishes progress across repositories from a score for one repository. The compiled skills guide now makes clear when the checklist becomes stale. The [Grafana fixture](../../examples/service-catalog/fixtures/grafana.ndjson) distinguishes a measured zero from an absent series. These observations concern the edits. Prior release assessments remain attributed to their original reviewers.

For the next reader trial, draw six openings without replacement from the 212 directly edited article pages and five walkthroughs. The homepage uses a different layout. Shared templates, previously reviewed pilots, the guide and retained posts have no new independent article pair. Randomize which version appears first for each draw. Show the task and surrounding text, ask one question at a time and accept a blend or neither. A preference on six openings cannot establish the quality of every procedure.

## Reader trial results

The editor saw the openings one at a time with the page context. We randomized the order within each pair and revealed the key after the last choice.

| Page | Rewrite | Choice | Opening kept |
| --- | --- | --- | --- |
| Brand a portal or report | A | B | Original |
| GitHub Actions standards | B | A | Original |
| Replay a portal tree on a second host | A | A | Rewrite |
| Build Seikika | B | B | Rewrite |
| Seikika blog | A | B | Original |
| HTTP connector configuration | B | Either | Rewrite |

The editor preferred three originals and two rewrites and accepted either HTTP introduction. We kept the revised HTTP opening because it was already in the draft. Restoring the three preferred originals leaves 210 directly edited site pages in this pass. The counts above describe the draft before the trial.

The editor gave no reasons for these six choices. They establish which openings to keep on these pages. For future comparisons, include the existing passage as a candidate and allow a tie. Test body sections separately before drawing conclusions about longer procedures.

## Body passage trial

We found 22 distinct candidate passages across 18 pages in the edited articles and walkthroughs. We compared corresponding sections below headings, excluded openings, code and markup blocks, and kept prose pairs of 18 to 175 words per version. We skipped whitespace-only changes and repeated openings. We drew six passages at random, removing the rest of a page after its first draw. We randomized the sides for each pair and included surrounding context.

| Passage | Rewrite | Reader's choice | Result |
| --- | --- | --- | --- |
| Cross-team testing requirement | B | Strongly B | Kept the example with ten repositories. |
| Quickstart repair | A | B, strength unspecified | Restored the original. The reader found it more explicit. |
| Airbyte comparison | A | Strongly B | Restored the original introduction to the table. Seven other protocol tables used the identical paragraph, so we applied the same edit there. |
| Catalog record | B | Strongly B | Kept the missing filename. The reader objected to using “fact” as a meaningful noun here. |
| Two test runs | B | Strongly B | Kept the question about why the decision changed. The reader valued the chance to reason it through. |
| Documentation task list | A | Neither | Both used “Try OpenClauseSpec”. The reader found the link ambiguous. |

The trial favored three rewrites and two originals. The new link “Apply the same release rule to Python and Rust test results” is an editorial follow-up that the reader has yet to rate. The browser demo shows that both suites meet the one-pass requirement. With twelve passes required, Click still passes and itoa falls short with eleven.

This sample covers a small set of changed passages. The link issue appeared in both versions. Future reviews should leave room for a shared problem and record strength only when the reader supplies it.
