---
title: Fleet lint adoption without Seikika
description: Compare a scripted search-and-report, GitLab Code Quality, SonarQube, Sourcegraph and catalog scorecards with Seikika for ESLint adoption across many repositories.
sidebar:
  order: 10
relationship: complement
peer: Fleet lint reporting
last_verified: 2026-12-05
claim_sources:
  - https://eslint.org/blog/2025/04/introducing-bulk-suppressions/
  - https://docs.sonarsource.com/sonarqube-server/2025.3/analyzing-source-code/importing-external-issues/external-analyzer-reports
  - https://docs.gitlab.com/user/search/advanced_search/
  - https://sourcegraph.com/docs/code-insights/references/common-use-cases
  - https://github.com/seikika/seikika/tree/main/examples/frontend-lint-fleet
---

A front-end platform team that wants to know how ESLint is used across hundreds of repositories
has four common alternatives to Seikika. One answer comes first: **for a one-off snapshot, a
script plus a coding agent is the fastest route.** Seikika earns its place once the question
repeats. That happens when the same definition must be rerun next month, rerun by each team in its own
checkout, and turned into a gate that stops regressions.

This comparison uses the [front-end lint fleet example](/examples/frontend-lint-fleet/): fifteen
GitLab projects, with real ESLint, Oxlint and Biome reports. It has not yet been measured with agents. A
[pre-registered benchmark](#what-has-not-been-measured) will compare Seikika against the
script-and-agent route.

## What each route answers

| Question | Script and agent | GitLab Code Quality | SonarQube | Sourcegraph Code Insights | Catalog scorecards | Seikika `frontend-lint` |
|---|---|---|---|---|---|---|
| Which repositories have an ESLint config? | Yes, as written that day | No | No | Yes, with history | Yes, with a file check | Yes, per `package.json` directory |
| Does CI fail when ESLint fails? | If the script reads CI files | No | Quality gate, not the lint job | Search for `allow_failure` | Custom check | Yes on GitLab, from the job's `allow_failure`; unknown elsewhere |
| How many errors are there now? | Only if the script reruns ESLint or fetches artifacts | Per pipeline, per project | Yes, imported ESLint JSON | No | Only data you push | Yes: the report CI kept, or a local run |
| Does each package use the org's rules? | If the script parses configs | No | No | Search for the import | Custom check | Yes, from the linter's `--print-config`, with a policy for Oxlint and Biome |
| Are unreadable projects counted? | Usually dropped silently | n/a | Not analyzed | Not indexed | Depends on the integration | Yes, as unknown |
| Can a team rerun the same score locally? | No | In its pipeline | With a local scanner | No | No | Yes, same ids and levels |
| Does a regression fail a merge request? | No | Shows new issues in the merge request | Quality gate | No | Varies by product | Ratchet on any rule |

The script-and-agent row assumes `glab api`, a shallow clone per project and an agent-written
HTML page. On GitLab Free, group-wide code search is not available: GitLab's advanced search,
which searches code across a group, is a Premium and Ultimate feature. So the script clones.

## When to keep the alternative

- **Script and agent.** Keep it for a single audit you will not repeat. It needs no new tool and
  gives a first answer quickly. Its definitions live in a prompt, so the next run can count differently. It
  cannot give a team the same score in its checkout, and projects it cannot read disappear.
- **GitLab Code Quality.** Keep it for merge request feedback inside one project. The example's
  shared CI job publishes a Code Quality report too. It does not tell a platform team which
  projects have adopted the linter.
- **SonarQube.** Keep it if it is already your quality gate. It imports ESLint JSON reports
  through `sonar.eslint.reportPaths` but does not run ESLint. Those external rules cannot be
  managed in its quality profiles, and it does not score configs, hooks or CI enforcement.
- **Sourcegraph.** Its Code Insights count search matches over time, across tens of thousands of
  repositories, and `repo:has.file()` selects repositories by file. That is the strongest
  alternative for *config* adoption trends. It does not read pipeline artifacts, so it cannot say
  whether the code passes.
- **Catalog scorecards (Backstage Tech Insights, Cortex, OpsLevel, Port, DX).** From their
  documentation, not tested here: they score catalog entities, usually a service or repository,
  with file and API checks, and measured lint results arrive through data you push. If your
  catalog is already in one of them, push the linter reports your CI keeps into it instead of
  adopting a second portal.

## Where Seikika does not fill the gap

These limits come from building the example:

- **No central scan farm.** Seikika does not run ESLint for projects whose CI keeps no report.
  Their packages are unmeasured, and `measured` fails.
- **GitLab only, for fleets.** Whether CI blocks comes from GitLab's jobs API. A project on Jenkins
  is listed and its setup is read, but blocking is unknown. CI path filters are not evaluated: the
  latest default-branch pipeline is read as it is.
- **Rules from one file per package.** The shared rules are read from `--print-config` for one
  file in each package, so a rule turned on only for other files is missed.
- **No rollout of fixes.** Sourcegraph Batch Changes or Renovate-style merge requests can apply the
  shared config to many repositories. Seikika shows what to change and gives an agent the
  [skill](https://github.com/seikika/seikika/blob/main/packages/frontend-lint/skills/raise-lint-level/SKILL.md),
  one repository at a time.

For bulk suppressions, use ESLint's own feature, `eslint-suppressions.json`, added in ESLint 9.24. It covers
most of what [Betterer](/compare/betterer/) did for ESLint. Seikika counts suppressions as debt
instead of replacing them.

## What has not been measured

No agent has run this comparison yet. The DX benchmark `frontend-lint-fleet` is pre-registered,
with its bar set before any run. Fresh agents answer the platform team's questions about the
example fleet twice: once with `glab` and a script, once with Seikika. The scorer compares their
answers with the committed fixtures. Until it runs, the table above describes what each route can
read, not how well agents use it.
