# Front-end lint adoption across a fleet

**Status:** built as a worked example and a package. This covers
[examples/frontend-lint-fleet](../../examples/frontend-lint-fleet/README.md),
[packages/frontend-lint](../../packages/frontend-lint/README.md) and
[npm/lint-inventory](../../npm/lint-inventory/README.md). Its DX benchmark is pre-registered and has
not run ([experiments/frontend-lint-fleet-ab](../../experiments/frontend-lint-fleet-ab/README.md)).

**Box or tool.** Both, kept apart. lint-inventory is a standalone tool: it reads lint setups and
reports and prints facts with no policy, and works the same outside Seikika. `mirror.py` is a jig
that copies a GitLab group to disk. The package and the portal are the box: they carry the tool
through the runner's NDJSON slot, and score, waive, ratchet and report its facts.

## 1. Conclusions

1. **Real lint scores across a fleet need the linter's own output, not configuration.** The
   package treats configuration as bronze and requires a measured, clean, current result for
   silver. Of the 15 front-end packages in the example, 11 have a config. Only 6 meet silver.
2. **The cheapest source of measured results is the team's own CI.** A shared CI/CD component that
   keeps `eslint-report.json` as an artifact gives the platform team a result per project from the
   default branch, with no central compute. The evidence ladder (§2) falls back to a central scan,
   then a local run.
3. **The same standard runs in a checkout and across the fleet, with the same entity ids.** A
   team, or its agent, reruns its own level, fixes the lowest failing rule and records the gain
   with the ratchet. The platform team's report agrees once the default branch's pipeline has run.
4. **Policy belongs to the organization, not the tool.** `linterPolicy` lets an organization accept ESLint
   only, prefer ESLint (Oxlint carries the org plugin through `jsPlugins`), or accept any
   compatible linter. Biome cannot run ESLint plugins, so under `prefer-eslint` it needs a waiver
   that cites the organization's own decision record (D01M90YXPQ6PSWJBAHWRSE9ZFPJ).
5. **Seikika lacks a fleet mirror and file reads through its forge connectors.** Most of the
   friction in §4 is there. The example's mirror is a script that should become a
   command.

## 2. Evidence ladder

| Rung | Source | `measuredBy` | Cost | What it proves |
|---|---|---|---|---|
| 0 | Nothing read (empty, no access) | project `status` | none | Unknown; kept in the denominator by `-inventory` |
| 1 | Static inventory: deps, config, imports, rules, CI, hooks, agent docs | — | one sparse clone | Intent and enforcement (bronze and part of silver) |
| 2 | The latest successful default-branch pipeline's artifact | `ci` | an API call | The code passes the team's own linter run |
| 3 | The child portal's own report (federation) | planned | a report read | The team's full scorecard, as they see it |
| 4 | A central scan with the organization's pinned toolchain | `central` | compute per project | A result for projects that publish none |
| — | A local run in a checkout (`--run`) | `local` | the developer's machine | The team's loop, before they push |

Rung 2 is the golden path: the shared ESLint component (`ci-components/eslint@3.2.0` in the
example) publishes ESLint's built-in JSON format under a stable name. lint-inventory also reads
SARIF, Oxlint JSON and GitLab Code Quality, so a team on another linter is still measured. An artifact
from an older commit is read but fails `measured-current`.

ESLint's own features carry the rest: bulk suppressions (`eslint-suppressions.json`, ESLint
9.24+) let a rule become an error without a big-bang fix. Bulk-suppressed findings count as debt,
not errors. `eslint-disable` directives are counted separately (`inlineSuppressed`).

## 3. Golden paths and policy

| Path | Package rule it moves |
|---|---|
| Shared config `@acme/eslint-config` (flat config) | `linter-configured`, `supported-version`, `org-rules` |
| Org plugin `@acme/eslint-plugin`, also under Oxlint `jsPlugins` | `org-rules` |
| Shared CI component publishing `eslint-report.json` | `blocks-ci`, `measured`, `measured-current` |
| `eslint --fix` with the plugin's fixers; bulk suppressions for the rest | `measured-clean` |
| husky + lint-staged or lefthook; a line in `AGENTS.md` | `guarded-before-commit`, `agents-know-the-command` |

The org plugin's rules are what generic rule sets cannot know: no deep imports into the design
system, prefer its components over raw elements (JSX and Vue templates), no legacy HTTP client.
`no-deep-imports` fixes named imports itself, so `eslint --fix` is part of the golden path.

## 4. Gaps found in Seikika

Each gap names the workaround the example uses.

| # | Gap | Workaround here | Proposed fix |
|---|---|---|---|
| G1 | The GitLab connector lists projects but cannot read repository files or job artifacts | `mirror.py` (sparse partial clone + artifacts API) | A forge `read` capability for files and artifacts, behind the forge contract |
| G2 | No fleet mirror primitive; GitHub org mode hardcodes zizmor inside the workspace connector | `mirror.py` writing `.fleet.json` per project | `seikika fleet mirror --forge … --files … --artifacts …` |
| G3 | Connectors run in parallel with no ordering, so a mirror cannot feed a scan in one report | The mirror runs before the report | Connector `after:` ordering, or the mirror as a built-in stage |
| G4 | The runner has no per-directory fan-out, no multi-document SARIF, and no JUnit or generic JSON parser | lint-inventory does the fan-out and parsing | Runner `foreach:` over globs; more parsers |
| G5 | The workspace connector has no ESLint, Biome, Oxlint, hook, GitLab CI or Jenkins facts; its CI facts are GitHub-only | lint-inventory | Keep it in the tool; document the NDJSON contract instead of growing the connector |
| G6 | No report source for a static `report.json` URL or a CI artifact (rung 3) | Not built | A `report:` source that reads a child's published report |
| G7 | S4S scored the fixture fleets' `package.json` and `CLAUDE.md` files as Seikika's own, and the ratchet failed on them | The workspace connector's `exclude` list | Nothing in the product; the example portal should say which paths it owns, so S4S could exclude them itself |
| G8 | Each example portal is wired into CI by hand | One CI step | Discover `examples/*/seikika.yaml` as the GitLab job discovers `acceptance-gitlab.py` |
| G9 | No GitLab child-report discovery for federation | Not built | Federation over GitLab project artifacts |
| G10 | No rollup of a scorecard across related entities: a project's level from its units | The project scorecard only says whether it was read | `rollup:` on a relation (lowest, share at level) |
| G11 | `--fixtures` is all-or-nothing, so canned NDJSON must be regenerated and diffed in CI | A diff step in CI | Fixture recording: `report --record fixtures/` |
| G12 | A waiver could cite only `../docs/decisions/<id>.md` | **Fixed:** D01M90YXPQ6PSWJBAHWRSE9ZFPJ, a path ending in `.md` | — |
| G13 | `validate` accepts a relation expression that returns a string, then `report` drops every entity | Wrapped in a list | Type-check relation expressions in `validate` |
| G14 | `dataFrom` turns a rule's deliberate `null` (unknown) into a failure | `dataFrom` removed from the measured rules | Let a rule opt out of `dataFrom` coercion |
| G15 | CEL has no `join()` for evidence strings | `map()` into a list | Add `strings.join` |
| G16 | A YAML flow map in a description breaks on commas | Quoted strings | A clearer validate message pointing at the comma |
| G17 | Package array parameters cannot be appended to, only replaced | The tool takes no policy; CEL applies it | `with: {command+: [...]}` or documented composition |
| G18 | No group-by-namespace (team) view in the report | Namespaces are fields | A report grouping by any field |
| G19 | lint-inventory is not published; the package's default command assumes it is on `PATH` | A shim in the team loop | Publish to npm, or declare it in the package's `tools:` |
| G20 | A level ignores unknown rules unless the whole level is unknown (`level_ignoring_unknown`), though v1-spec §6 says every rule must pass | A `measured` rule that fails when there is no result | Decide which behavior is intended; document it on the scorecard page |
| G21 | Including one package twice over the same records collides on entity ids, and the first include's scores disappear without a warning | One test portal per policy | Validate duplicate ids across kinds; or kind-scoped ids |
| G22 | The site's link check rejected links to worked-example pages, which an Astro dynamic route renders from `examples/*/story.md` | **Fixed:** the workspace connector resolves `/examples/<id>/` from the story | — |

Also open in the tool: static config reading cannot resolve per-file overrides (a
`--print-config` run per unit would). CI files are read line by line, so a flow-style job
(`script: [eslint .]`) is missed; the fixtures keep block style (D01M9100RE1QDDNE6ADBP92W5PS).
Biome's `format` diagnostics count as errors.

## 5. Seikika on itself

The [`.seikika/`](../../.seikika/README.md) portal holds this repository to the same standards. Building this example
exercised the maintainer layer, and these notes record where it was slow or missing a
command:

- **Fast where it should be.** `seikika report` over the 15-project mirror takes about 0.2 s, and
  0.13 s with `--fixtures`. The team loop, with seven report runs and real ESLint, takes about 13 s. The
  live GitLab acceptance takes about 34 s after GitLab boots.
- **Missing commands.** There is no command for "show me one entity's scorecard": `explain` needs a
  served portal, so the skill pipes `report -o json` through `jq`. Git has `git show <rev>`;
  Seikika needs `seikika show <id>` that works on a checkout. There is no `seikika fixtures
  record` (G11). Mirroring is a script (G2).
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
- [Git partial clone](https://git-scm.com/docs/partial-clone) and
  [sparse-checkout](https://git-scm.com/docs/git-sparse-checkout)
- Hands-on results are in [the research log entry](../research-log/2026-12-04-front-end-lint-fleet-eslint-oxlint-and-biome-hands-on-and-a.md).
