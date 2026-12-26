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
about one gap. The third found neither again. It saw the joined code, and its assessments are the ones in
`.seikika/assessments/page-experience/`. Twelve criteria still fail and one is unsure, because the portal held no
approval to follow. Open findings include diagnostics that alarm while sources are being read, problems on
Operations that link nowhere, a search that does not say how many matches it left out, and Home losing the
reader's row on Back. Two reviewers can differ on a page, so one page's change between rounds says less than the
findings do.

**Limits.** The timings are single runs on a shared machine, not a benchmark. The skipped jobs would make filling
slower. The `sdk-docs` record kind was not read, because its build fails in this container.

**Rerun:** `mise run acceptance:self-pages`.
