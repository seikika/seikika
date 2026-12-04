---
title: Score ESLint adoption across a GitLab group
description: Find which front-end packages have a configured, enforced and measured linter, from the CI reports teams already publish, then raise one repository's level with the same standard.
tool: ESLint
fixtureReport: true
---

A front-end platform team publishes a shared ESLint config, an org plugin and a CI job. It wants
to know which of the group's front-end packages actually use them, and whether their linter
results are clean. The [frontend-lint package](/packages/frontend-lint/) scores each
`package.json` directory with a browser dependency. That covers each package of a monorepo and a front
end three directories deep in a Python repository. Results come from the report each project's
default-branch pipeline published. Where a project publishes none, they come from the team's own
scan.

## Read the fleet

Open the fixture scorecards and select **Front-end lint adoption**. Fifteen front-end packages are in
scope and six meet the silver campaign. The rest show different kinds of failed adoption:

- `web/checkout` has a CI job allowed to fail, two errors and suppressed debt;
- `marketing/landing` has ESLint installed but no config;
- `data/analytics` has a dashboard on ESLint 8 that the central scan cannot run;
- two packages in `web/frontend-monorepo` have no linter at all.

`labs/edge-widgets` runs the org plugin under Oxlint and passes `org-rules`. `mobile/companion-web` uses Biome, so its
`org-rules` failure is waived by the organization's decision record until it expires. Two
projects the audit token could not read stay in the inventory scorecard as unknown.

## Verify the fixture

From a source checkout with the CLI built, run:

```sh
target/debug/seikika test examples/frontend-lint-fleet
target/debug/seikika report examples/frontend-lint-fleet --fixtures -o web --out /tmp/frontend-lint
node examples/frontend-lint-fleet/tools/team-loop.mjs
```

The 17 assertions pin the levels above. The last command installs the pinned linters with `npm ci`,
checks that every committed report is what those linters produce, and replays the checkout team's
loop. The team adopts the standard, sees bronze and fixes its way to silver, and then a regression fails the ratchet.
With Docker, `acceptance-gitlab.py` runs the same mirror against GitLab CE with a read-only group
token. [Example source and live run](https://github.com/seikika/seikika/tree/main/examples/frontend-lint-fleet) · [ESLint bulk suppressions](https://eslint.org/docs/latest/use/suppressions) · [GitLab CI/CD components](https://docs.gitlab.com/ci/components/)
