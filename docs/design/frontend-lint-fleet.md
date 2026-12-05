# Front-end lint adoption across a fleet

**Status:** built as a worked example and a package. This covers
[examples/frontend-lint-fleet](../../examples/frontend-lint-fleet/README.md) and
[packages/frontend-lint](../../packages/frontend-lint/README.md). Its DX benchmark is pre-registered and has
not run ([experiments/frontend-lint-fleet-ab](../../experiments/frontend-lint-fleet-ab/README.md)).

**Box or tool.** This is about the box. The tools are ESLint, Oxlint and Biome, and GitLab: each
states a fact it owns (a report, a printed configuration, a job's `allow_failure`). Seikika's
built-in connectors carry those facts, and the package scores, waives, ratchets and reports them.
An earlier version shipped its own tool, lint-inventory, which re-derived those facts from config
and CI files; it was removed (D01M92HY0RPCR5Q727VFXCT775B, §2).

## 1. Conclusions

1. **Real lint scores across a fleet need the linter's own output, not configuration.** The
   package treats configuration as bronze and requires a measured, clean, current result for
   silver. Of the 15 front-end packages in the example, 11 have a config. Only 5 meet silver.
2. **The cheapest source of measured results is the team's own CI.** A shared CI/CD component that
   keeps `eslint-report.json` and `--print-config` as artifacts gives the platform team a result,
   and the rules actually on, per package from the default branch, with no central compute.
3. **The same standard runs in a checkout and across the fleet, with the same entity ids.** A
   team, or its agent, reruns its own level through the workspace and runner connectors, fixes the
   lowest failing rule and records the gain with the ratchet. The platform team's report agrees
   once the default branch's pipeline has run.
4. **Policy belongs to the organization, not the tool.** `linterPolicy` lets an organization accept ESLint
   only, prefer ESLint (Oxlint carries the org plugin through `jsPlugins`), or accept any
   compatible linter. Biome cannot run ESLint plugins, so under `prefer-eslint` it needs a waiver
   that cites the organization's own decision record (D01M90YXPQ6PSWJBAHWRSE9ZFPJ).
5. **Each fact should come from the tool that owns it.** Reading the linters' and GitLab's own
   answers made the package smaller and its tests sharper: fixtures are real tool output, and a
   live GitLab run must give the committed records exactly. What no source states (Jenkins
   blocking, CI path filters) is unknown rather than guessed.

## 2. Where the facts come from

| Fact | Owner | In a checkout | Across a GitLab group |
|---|---|---|---|
| Packages and dependencies | `package.json` | workspace connector | gitlab connector, `repository` (tree and raw files) |
| Config, hook, agent and suppression files | the files | workspace `file` records with `counts` | gitlab `file` records with `read` and `counts` |
| A lint result, per package | ESLint JSON; Code Quality (Biome, Oxlint); SARIF | runner `parse` with `units` | the job's artifact, rolled up by `units` |
| Rules switched on | the linter's `--print-config` | runner job `per: unit` | a `{unit}/eslint-config.json` artifact |
| Whether CI blocks, for which commit | GitLab's pipeline and jobs API | unknown | `allow_failure`, status, the pipeline's `sha` |

The roll-up is the connector SDK's (`seikika_connect::lint`), so all three connectors attribute
the same way. A file's findings count for the deepest package directory above it. A setup file
governs every package at or below its directory (`unitAndBelow`). A report that lists clean files
(ESLint JSON) scores only the packages it linted. An issue-only report scores every package under
the directory it ran in. An artifact from an older commit is read, but fails `measured-current`.
GitLab lists a `[skip ci]` commit's pipeline as finished; the connector reads the pipeline
before it.

ESLint's own features carry the rest: bulk suppressions (`eslint-suppressions.json`, ESLint
9.24+) let a rule become an error without a big-bang fix. Bulk-suppressed findings count as debt,
not errors.

**What was removed, and why.** lint-inventory was an npm CLI every operator had to install. It
parsed ESLint configs and CI YAML statically, covered GitLab, GitHub, Jenkins and three linters,
and so broke when a format changed and was hard to prove correct. The narrower scope that
replaced it is accepted in D01M92HY0RPCR5Q727VFXCT775B: Jenkins blocking, CI path filters and
rules without a printed configuration are unknown, and there is no central scan.

## 3. Golden paths and policy

| Path | Package rule it moves |
|---|---|
| Shared config `@acme/eslint-config` (flat config) | `linter-configured`, `supported-version`, `org-rules` |
| Org plugin `@acme/eslint-plugin`, also under Oxlint `jsPlugins` | `org-rules` |
| Shared CI component keeping `eslint-report.json` and `--print-config` | `blocks-ci`, `measured`, `measured-current`, `org-rules` |
| `eslint --fix` with the plugin's fixers; bulk suppressions for the rest | `measured-clean` |
| husky + lint-staged or lefthook; a line in `AGENTS.md` | `guarded-before-commit`, `agents-know-the-command` |

The org plugin's rules are what generic rule sets cannot know: no deep imports into the design
system, prefer its components over raw elements (JSX and Vue templates), no legacy HTTP client.
`no-deep-imports` fixes named imports itself, so `eslint --fix` is part of the golden path.

## 4. Gaps found in Seikika

Each gap names the workaround the example uses.

| # | Gap | Workaround here | Proposed fix |
|---|---|---|---|
| G1 | The GitLab connector lists projects but cannot read repository files or job artifacts | — | **Fixed:** `repository` reads the tree, raw files, the latest default-branch pipeline's jobs and their artifacts |
| G2 | No fleet mirror primitive; GitHub org mode hardcodes zizmor inside the workspace connector | — | **Fixed for GitLab** by G1: nothing is mirrored. GitHub org mode is unchanged |
| G3 | Connectors run in parallel with no ordering, so a mirror cannot feed a scan in one report | — | No longer arises: the gitlab connector reads the forge directly |
| G4 | The runner has no per-directory fan-out | — | **Fixed:** `units` rolls a report up to packages; `per: unit` runs a job per package. JUnit and generic JSON parsers are still missing |
| G5 | The workspace connector has no lint facts | — | **Fixed** without linter knowledge in the connector: `units`, `files` and `counts` are general, and the linters print their own facts |
| G6 | No report source for a child's published `report.json` (its own scorecard, through federation) | Not built | A `report:` source that reads a child's published report |
| G7 | S4S scored the fixture fleets' `package.json` and `CLAUDE.md` files as Seikika's own, and the ratchet failed on them | The workspace connector's `exclude` list | Nothing in the product; the example portal should say which paths it owns, so S4S could exclude them itself |
| G8 | Each example portal is wired into CI by hand | One CI step | Discover `examples/*/seikika.yaml` as the GitLab job discovers `acceptance-gitlab.py` |
| G9 | No GitLab child-report discovery for federation | Not built | Federation over GitLab project artifacts |
| G10 | No rollup of a scorecard across related entities: a project's level from its units | The project scorecard only says whether it was read | `rollup:` on a relation (lowest, share at level) |
| G11 | `--fixtures` is all-or-nothing, and there is no `report --record` | The gitlab fixtures are recorded by a connector test (`SEIKIKA_UPDATE_FIXTURES=1`); the checkout's by `regen-evidence.mts` | Fixture recording: `report --record fixtures/` |
| G12 | A waiver could cite only `../docs/decisions/<id>.md` | **Fixed:** D01M90YXPQ6PSWJBAHWRSE9ZFPJ, a path ending in `.md` | — |
| G13 | `validate` accepts a relation expression that returns a string, then `report` drops every entity | Wrapped in a list | Type-check relation expressions in `validate` |
| G14 | `dataFrom` turns a rule's deliberate `null` (unknown) into a failure | `dataFrom` left off the measured rules | Let a rule opt out of `dataFrom` coercion |
| G15 | CEL has no `join()` for evidence strings | `map()` into a list | Add `strings.join` |
| G16 | A YAML flow map in a description breaks on commas | Quoted strings | A clearer validate message pointing at the comma |
| G17 | Package array parameters cannot be appended to, only replaced | — | No longer arises here: the package takes no command |
| G18 | No group-by-namespace (team) view in the report | Namespaces are fields | A report grouping by any field |
| G19 | lint-inventory was not published, and every operator had to install it | — | **Fixed** by removing it (D01M92HY0RPCR5Q727VFXCT775B) |
| G20 | A level ignores unknown rules unless the whole level is unknown (`level_ignoring_unknown`), though v1-spec §6 says every rule must pass | A `measured` rule that fails when there is no result | Decide which behavior is intended; document it on the scorecard page |
| G21 | Including one package twice over the same records collides on entity ids, and the first include's scores disappear without a warning | One test portal per policy | Validate duplicate ids across kinds; or kind-scoped ids |
| G22 | The site's link check rejected links to worked-example pages, which an Astro dynamic route renders from `examples/*/story.md` | **Fixed:** the workspace connector resolves `/examples/<id>/` from the story | — |
| G23 | `report --update` refused any unknown rule, so a checkout could never update its baseline while `blocks-ci` was unknown there | — | **Fixed:** an unknown the baseline already records no longer blocks `--update` or `--ci`; `--fail-on-unknown` still fails it |
| G24 | A runner command through `npx` loses the linter's flags: npm reads `--print-config` as its own | `npx --no -- eslint …` in the team portal | Say so in the runner reference; or a `node_modules/.bin` lookup in the runner |
| G25 | The fake GitLab API differed from GitLab CE in three ways that hid bugs: Auto DevOps runs where no CI file exists, a closed repository shows no default branch (the connector called it empty, a false pass), and a `[skip ci]` pipeline is listed as finished | — | **Fixed:** the connector reads `empty_repo` and skips skipped pipelines; the fake API and the acceptance now follow GitLab |
| G26 | A fixture checkout in this repository made a bare file name ambiguous: the package's local test repository had its own `AGENTS.md`, so an assessment citing `AGENTS.md` lost its citation and failed `cites-everything` | The fixture names its agent file `CLAUDE.md`, the other name `agentFiles` accepts | Let a test portal's connector roots count as nested repositories when citations are resolved, as `.git` and `.fleet.json` already do |
| G27 | An independent review of this change found four bugs no test covered: a resync with `repository` dropped `ciLint` from projects; a resync that asked for no repository kind still read every repository; the nearest bulk-suppression file was the last by entity id, not the deepest; and a Code Quality or SARIF report from a job that ran in a package directory lost its findings, so the package scored clean | — | **Fixed,** each with a test that fails on the old code: a report's paths are read in its artifact's directory first, and findings in files the commit does not hold make the report an error for every package it covers |

Also open: a printed configuration is for one file per package (`<package>/index.js`), so a rule
on only for other files is missed. Biome's `format` diagnostics count as errors.

## 5. Seikika on itself

The [`.seikika/`](../../.seikika/README.md) portal holds this repository to the same standards. Building this example
exercised the maintainer layer, and these notes record where it was slow or missing a
command:

- **Fast where it should be.** `seikika report` over the 15-project fixtures takes about 0.3 s.
  Rerunning every linter and the checkout's connectors (`regen-evidence.mts --check`) takes about
  3 s, and the team loop, with six report runs and real ESLint, about 5 s more. The live GitLab
  acceptance seeds and reads both fleets (26 projects) in under a minute after GitLab boots.
- **Missing commands.** There is no command for "show me one entity's scorecard": `explain` needs a
  served portal, so the skill pipes `report -o json` through `jq`. Git has `git show <rev>`;
  Seikika needs `seikika show <id>` that works on a checkout. There is no `seikika fixtures
  record` (G11).
- **The live run paid for itself.** Comparing the connector's live records with the committed
  fixtures, field by field, found G25's three differences on its first run. A level-only
  comparison would have caught one.
- **Silent failures were the costliest.** G13 and G21 each dropped every entity of a kind without an
  error. G20 let a unit with no data reach silver. Each took longer to find than to fix. A
  standard's author needs `validate` to catch these, as `git fsck` would.
- **The checks pyramid held.** The package's own fixture portals caught a grammar bug in the
  evidence, the empty Code Quality case and the missing `measured` rule before the example did.

## Sources

- [ESLint configuration files](https://eslint.org/docs/latest/use/configure/configuration-files)
- [ESLint bulk suppressions](https://eslint.org/docs/latest/use/suppressions) and the
  [v9.24.0 announcement](https://eslint.org/blog/2025/04/introducing-bulk-suppressions/)
- [ESLint formatters](https://eslint.org/docs/latest/use/formatters/)
- [Oxlint JS plugins](https://oxc.rs/docs/guide/usage/linter/js-plugins)
- [Biome reporters](https://biomejs.dev/reference/reporters/)
- [GitLab CI/CD components](https://docs.gitlab.com/ci/components/) ·
  [Code Quality](https://docs.gitlab.com/ci/testing/code_quality/) ·
  [Job artifacts API](https://docs.gitlab.com/api/job_artifacts/) ·
  [Group access tokens](https://docs.gitlab.com/user/group/settings/group_access_tokens/)
- [GitLab pipelines API](https://docs.gitlab.com/api/pipelines/) ·
  [Jobs API](https://docs.gitlab.com/api/jobs/) ·
  [Skipping pipelines](https://docs.gitlab.com/ci/pipelines/#skip-a-pipeline)
- [ESLint command line (`--print-config`)](https://eslint.org/docs/latest/use/command-line-interface)
- Hands-on results are in the research log: [2026-12-04](../research-log/2026-12-04-front-end-lint-fleet-eslint-oxlint-and-biome-hands-on-and-a.md)
  and [2026-12-05](../research-log/2026-12-05-front-end-lint-fleet-without-lint-inventory-facts-from-their.md).
