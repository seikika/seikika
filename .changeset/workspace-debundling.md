---
"seikika": minor
"actions/report": patch
---

**Breaking:** the workspace connector is split by audience (docs/design/workspace-debundling.md). Child portals and GitHub organization inventory (`portals`, `git`, `githubOrg`) move to the new `builtin:federation` connector, and assessment files (`assessments`, `assessmentManifest`) to `builtin:assessments`, which the core now declares for every portal's reserved `seikika-assessments` connector, so install `seikika-connector-assessments` beside `seikika` (the release installers, the report Action and the image do). `federation.children` declares `builtin:federation` for you, and the server forwards a GitHub token only to that package. `builtin:workspace` keeps the checkout facts and stops at start, naming the replacement, when a moved key is set. Facts only Seikika's own repository reads move to an unreleased connector, and the generic `doc` record no longer carries `hasStatus`, `hasSources` or `missingDecisions`.
