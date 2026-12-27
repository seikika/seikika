---
date: 2026-12-27
---

# Seventh reading of Seikika's own portal

**Finding.** Two new agent reviewers passed 26 of 35 criteria on the seven pages that readers start from. After nine
fixes, the same two looked again and passed 28. Two of the fixes had made new faults. The seven faults that they
named in the second look are fixed too, and no reviewer has judged those last fixes.

| Page | First look | Second look | What failed in the second look |
| --- | --- | --- | --- |
| Overview | 2 of 5 | 3 of 5 | Reviews that nobody had done counted as failures. "Items" and "entities" named the same thing. |
| Entity | 2 of 5 | 3 of 5 | A review could be "Not assessed" on one page and "Failed" on the next. A source without results was also "Outside scope". |
| Search | 4 of 5 | 4 of 5 | Back to an earlier search forgot the kind it was narrowed to. |
| Catalog | 5 of 5 | 5 of 5 | |
| Operations | 4 of 5 | 4 of 5 | Two kinds of record had the name of another kind. |
| Documentation | 5 of 5 | 5 of 5 | |
| Notifications | 4 of 5 | 4 of 5 | After "Show older", Back put the list out of order. |
| All | 26 of 35 | 28 of 35 | |

The sixth reading ended at 32 with other reviewers. The counts do not measure progress from one round to the next,
as [the first six readings](2026-12-26-seikikas-own-portal-read-as-a-reader-would.md) explain. The findings do.

**What the count of failures hid.** Home, the check map, and the standards pages counted a judged rule without an
assessment as a failure. An entity's own page already told the two apart. All of them now use one rule, in
`classify` of `npm/report-ui/src/model/observations.ts`. In the recorded copy of this repository's report, 72 of
786 failures were reviews that nobody had done. The share of checks that pass did not change.

**What a script checks now.** `mise run acceptance:self-pages` goes Back from a result, from another search, and
from a link that the page has twice. It also expects Operations to link its connectors.

**Faults that remain, none of which failed a criterion:**

- Operations names 3 of 14 broken links and not the files that hold them.
- A misspelled search gets no suggestion.
- The menu counts 1,099 documents beside the repository's 519 pages, without a reason.
- Operations lists 26 connectors and the catalog declares 27.
- "Newer data" pushes the content down on a phone.
- A failed load has the heading "HTTP 503" or "unavailable".

**Limits.** The maintainer's inbox was empty, so the reviewers put notifications into the browser's answers. Nobody
judged a page while its sources were read for the first time.
