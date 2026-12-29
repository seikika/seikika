---
date: 2026-12-26
---

# Seikika's own portal, read as a reader would

Hands-on, in a cloud container with four CPU cores and a debug build, on 2026-12-26. I served `.seikika`
without its test, lint and coverage jobs and opened it in Chromium at 1280 and 390 CSS pixels.

| What a reader met | Before | After |
|---|---|---|
| The report view, 105 s to answer | Pages still said "Loading…" after 9 s | 1.2 to 2.4 s to answer, pages shown in 3 to 6 s |
| Filling the workspace sources after a start | About 2 minutes | 45 s |
| The owner of everything, `group:maintainers` | "Not found" | A page with a purpose, links, members and 106 owned things |
| What the owner should look at, on the home page | "Nothing right now" | 59 of 106 entities fail a rule |
| Things listed on the owner's page | 5 of 106 (once the page existed) | 106, the same number as on the home page |
| Documentation | None | 578 documents, 497 of them in the handbook |
| Wider than a phone | A crate's page by 21 px, Operations by 23 px, search by 233 px | None |

**Causes.** Each expression on an entity page converted the entity to CEL again, so a page over a large catalog
paid for it thousands of times. Each record kind of a runner job started its own run of the job. The other rows
were gaps in `.seikika` or styles that no invented name was long enough to break.

**What found them.** Opening the pages found all but the search page, which the new browser check found on its
first run. Storybook's probe had passed on every one of them.

**Independent reviews.** Agents that had not built the pages judged the seven entry pages on the five
criteria of `page-experience`, with a new set of agents in each round.

| Page | First round | Second round, after fixes | Third round, after more fixes |
|---|---|---|---|
| Home (`overview`) | 1 of 5 | 3 of 5 | 2 of 5 |
| Entity | 2 of 5 | 3 of 5 | 4 of 5 |
| Catalog | 1 of 5 | 4 of 5 | 5 of 5 |
| Documentation | 2 of 5 | 2 of 5 | 4 of 5 |
| Search | 1 of 5 | 0 of 5 | 2 of 5 |
| Operations | 0 of 5 | 0 of 5 | 2 of 5 |
| Notifications | 1 of 5 | 2 of 5 | 3 of 5 |
| All | 8 of 35 | 14 of 35 | 22 of 35 |

The first round found that every page read "nothing", "none" or "not found" while its sources were still being
read, that Operations showed failed sources as merely unread, and that Back lost the filter and the place. The
second found that search left out the best match, and that Operations buried its own problems under 2,632 lines
about one gap. The third found neither again.

The findings of each round were fixed before the next. Two more rounds followed on later code, again with new
agents. After the fifth, its own reviewers tried the fixes and corrected their verdicts. That last column is a
second look by the same agents, not an independent round.

| Page | Fourth round | Fifth round | Second look by the fifth round's reviewers |
|---|---|---|---|
| Home (`overview`) | 2 of 5 | 2 of 5 | 3 of 5 |
| Entity | 2 of 5 | 2 of 5 | 3 of 5 |
| Catalog | 3 of 5 | 4 of 5 | 5 of 5 |
| Documentation | 5 of 5 | 3 of 5 | 4 of 5 |
| Search | 2 of 5 | 2 of 5 | 4 of 5 |
| Operations | 3 of 5 | 4 of 5 | 5 of 5 |
| Notifications | 2 of 5 | 4 of 5 | 5 of 5 |
| All | 19 of 35 | 21 of 35 | 29 of 35 |

The fifth round found two controls that did nothing: every link under "On this page" in Documentation, which the
fourth round had passed, and Home's link to the results. `scripts/ui-self-portal.cjs` now follows both. The
approvals, finished runs and failures that the portal does not hold were answered in the browser with invented
ones.

The sixth round read the pages after those fixes and after the fixes for what fresh readers of the guides had met.
Three new agents reviewed them. The same three then tried the fixes for their own findings: a second look again.

| Page | Sixth round | Second look by the sixth round's reviewers |
|---|---|---|
| Home (`overview`) | 4 of 5 | 4 of 5 |
| Entity | 4 of 5 | 4 of 5 |
| Catalog | 4 of 5 | 5 of 5 |
| Documentation | 5 of 5 | 5 of 5 |
| Search | 5 of 5 | 5 of 5 |
| Operations | 3 of 5 | 4 of 5 |
| Notifications | 5 of 5 | 5 of 5 |
| All | 30 of 35 | 32 of 35 |

Two reviewers can differ on a page, and later reviewers looked in other places, so the counts do not measure
progress from round to round. The findings do. The last assessments are in
`.seikika/assessments/page-experience/`. Three criteria still fail, all of them "plain words":

- Home is called "Overview" in the page's tab, and a link to investigate 41 items does not say they are crates.
- A finding's page shows its criterion as a code, such as `replaceable-defaults`.
- Operations names the affected kinds by their ids, such as `package-json`.

The reviewers also reported faults that did not fail a criterion. These remain:

- Operations can say "No problems found" for a moment, or for as long as the snapshot takes, before it lists problems.
- The Catalog shows entities at no level while their sources are unread. Its level dots differ only in color.
- Operations does not name the secret that a connector lacks, or link the connector.
- Approvals do not say who asked, or for what.
- A search for `portal` puts three tasks above the manifest reference.
- Documentation lists 515 pages and does not say why the Catalog counts 1,085 documents.

**Limits.** The timings are single runs on a shared machine, not a benchmark. The skipped jobs would make filling
slower. The `sdk-docs` job failed in some runs in this container and passed in others.

**Rerun:** `mise run acceptance:self-pages`.
