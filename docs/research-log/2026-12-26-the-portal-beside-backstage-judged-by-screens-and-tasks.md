---
date: 2026-12-26
---

# The portal beside Backstage, judged by screens and tasks

**Result.** Two portals served one catalog of 109 entities: a build of the effort branch, and Backstage 1.58.0
from its own generator in a production build. Three agents scored both before the fixes and three others
after them. Seikika went from behind on 12 of 14 dimensions to ahead on 13. Losses, scores and limits are in
[the audit](../audits/portal-and-backstage-2026-12-26.md).

**What ran.** Playwright 1.66.0 and axe-core 4.14.1 recorded 12 tasks, 12 pages and 6 states at 1280 and 390
pixels, light and dark. Every story of the report and the hosted portal passed its probe. The links a
catalog file declares are covered by a fixture in `packages/backstage/tests`.

**Worth knowing.** Backstage's search found nothing until its documentation index had run once. The first
Backstage recording needed the API definitions inlined in the catalog. Both are in the committed settings.
A reviewer's score moves with the portal beside it: the same Backstage pictures scored lower in round 2.
