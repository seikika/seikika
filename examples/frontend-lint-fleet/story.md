---
title: Score ESLint adoption across a GitLab group
description: Find which front-end packages have a configured, enforced and measured linter, from the reports and configuration their own CI jobs keep, then raise one repository's level with the same standard.
tool: ESLint
fixtureReport: true
---

A front-end platform team publishes a shared ESLint config, an org plugin and a CI job. It wants
to know which of the group's front-end packages actually use them, and whether their linter
results are clean. The [frontend-lint package](/packages/frontend-lint/) scores each
`package.json` directory with a browser dependency. That covers each package of a monorepo and a front
end three directories deep in a Python repository. Seikika's gitlab connector reads every fact from
its owner: the files from the repository, the result and the rules switched on from the artifacts
the default-branch pipeline kept, and whether the job may fail from GitLab. Nothing extra is
installed.

## Read the fleet

Open the fixture scorecards and select **Front-end lint adoption**. Fifteen front-end packages are in
scope and five meet the silver campaign. The rest show different kinds of failed adoption:

- `web/checkout` has a CI job allowed to fail, three errors and suppressed debt;
- `marketing/landing` has ESLint installed but no config;
- `data/analytics` has a dashboard on ESLint 8, with eslintrc and no CI lint;
- `internal/admin-console` runs CI on Jenkins, so GitLab cannot say whether it blocks;
- two packages in `web/frontend-monorepo` have no linter at all.

`labs/edge-widgets` runs the org plugin under Oxlint and passes `org-rules`. `mobile/companion-web` uses Biome, so its
`org-rules` failure is waived by the organization's decision record until it expires. A project
the reading token cannot open stays in the inventory scorecard as unknown.

## Verify the fixture

From a source checkout with the CLI built, run:

```sh
target/debug/seikika test examples/frontend-lint-fleet
target/debug/seikika report examples/frontend-lint-fleet --fixtures -o web --out /tmp/frontend-lint
node examples/frontend-lint-fleet/tools/team-loop.mts
```

The 16 assertions pin the levels above. The last command installs the pinned linters with `npm ci`,
checks that every committed report is what those linters produce, and replays the checkout team's
loop through Seikika's workspace and runner connectors. The team adopts the standard, sees bronze and fixes its way to silver, and then a regression fails the ratchet.
With Docker, `acceptance-gitlab.py` seeds the fleet into GitLab CE and checks that the gitlab
connector, with a read-only group token, reads the committed records. [Example source and live run](https://github.com/seikika/seikika/tree/main/examples/frontend-lint-fleet) · [ESLint bulk suppressions](https://eslint.org/docs/latest/use/suppressions) · [GitLab CI/CD components](https://docs.gitlab.com/ci/components/)
