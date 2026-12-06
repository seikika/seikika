# Front-end lint fleet

This example shows how a front-end platform team at a large organization scores ESLint adoption
across a GitLab group, and how one repository's team, or its agent, raises its own level with the
same standard. It covers the whole fleet, not one repository, and every result comes from a real
linter run.

| Milestone | What runs | Where |
| --- | --- | --- |
| Org report | The [frontend-lint package](../../packages/frontend-lint/README.md) over 15 GitLab projects, read by the gitlab connector | [`seikika.yaml`](seikika.yaml), [`fleet/`](fleet/) |
| Team loop | The same package in one repository, through the workspace and runner connectors: score, fix, ratchet | [`team-portal/`](team-portal/seikika.yaml), [`tools/team-loop.mts`](tools/team-loop.mts) |
| Golden path | The platform team's ESLint config, plugin and GitLab CI/CD component | [`fleet/acme/platform/`](fleet/acme/platform/) |
| Live GitLab | The gitlab connector against a disposable GitLab CE with a read-only group token | [`acceptance-gitlab.py`](acceptance-gitlab.py) |

The box and the tools: ESLint, Oxlint and Biome do the linting, and print their own reports and
configuration. GitLab says whether a job may fail and which commit it ran on. Seikika's
connectors read those answers, and the package scores, waives and ratchets them. Nothing in
between is new: there is no tool to install (D01M92HY0RPCR5Q727VFXCT775B).

## The fleet

`fleet/acme/` is a GitLab group named `acme`, as GitLab would serve it. Each project holds its
default branch's files. Its `.fleet.json` holds what GitLab answers about it: whether the token can
read it, and its latest default-branch pipeline's jobs, with their status, `allow_failure` and the
artifacts they kept (`.fleet/artifacts/`). The projects cover the adoption states a real
organization has:

| Project | State | Level |
| --- | --- | --- |
| `web/storefront` | The golden path: shared CI component (report and printed configuration), shared config, husky with lint-staged, `AGENTS.md` | gold |
| `platform/design-system` | pnpm monorepo, root config with a per-package override, lefthook, `CLAUDE.md` | gold (3 packages) |
| `labs/edge-widgets` | Oxlint, loading the org plugin through `jsPlugins`; keeps Code Quality and `--print-config` | silver |
| `web/checkout` | CI `allow_failure: true`, errors, bulk suppressions, no printed configuration | bronze |
| `mobile/companion-web` | Biome's Code Quality report; `org-rules` waived by the organization's ADR 0007 | bronze (format errors) |
| `internal/admin-console` | Vue on Jenkins: GitLab has no pipeline, so blocking is unknown and nothing is measured | bronze |
| `web/frontend-monorepo` | Turborepo: one app linted in CI, a shared package configured but not in CI, two packages with nothing; the pipeline ran on the previous commit | bronze, bronze, none, none |
| `data/analytics` | Python repository; the front end is at `services/reporting/web/dashboard`, ESLint 8 with eslintrc, no CI lint | none |
| `marketing/landing` | ESLint installed, never configured | none |
| `legacy/partner-portal` | jQuery, no linter | none |
| `platform/eslint-config` | The shared config and plugin, with RuleTester tests | out of scope |
| `platform/ci-components` | The shared ESLint job (`templates/eslint/template.yml`) | out of scope |
| `tools/release-bot` | A Node CLI | out of scope |
| `web/gift-cards` | Empty repository | read, nothing to lint |
| `data/ml-notebooks` | The reading token cannot open its repository | inventory unknown |

Five of fifteen front-end packages meet the adoption campaign (silver or better).

## Run it

From the repository root with the CLI built (`cargo build`), and Node 22.18 or later:

```sh
target/debug/seikika validate examples/frontend-lint-fleet
target/debug/seikika test examples/frontend-lint-fleet          # 16 assertions
target/debug/seikika report examples/frontend-lint-fleet --fixtures -o web --out /tmp/frontend-lint
```

`fixtures/gitlab.ndjson` is the gitlab connector's own reading of `fleet/`, through a fake GitLab
API that serves it (`cargo test -p seikika-connector-gitlab --test fleet_fixtures` fails when it is
stale). Open `/tmp/frontend-lint/index.html`, then **Scorecards → Front-end lint adoption**. Each
package's failing rules show the evidence, such as the job allowed to fail or the shared rule its
printed configuration turns off, and the fix. Against your own group, set `group`, `url` and
`GITLAB_TOKEN` (`read_api`), and drop `--fixtures`.

### Check the evidence is real

`tools/regen-evidence.mts` installs a pinned toolchain (ESLint 10.16.0, typescript-eslint 8.74.0,
eslint-plugin-vue 10.13.0, Oxlint 1.96.0, Biome 2.6.10, from npm on the first run, then cached).
For each project it runs the linter command its CI job runs, and keeps what the job keeps: the
report, and `--print-config` where the job prints it. A job's status follows the linter's exit
code. It also records the workspace and runner connectors' reading of the package's checkout test
(`packages/frontend-lint/tests/local/`).

```sh
node examples/frontend-lint-fleet/tools/regen-evidence.mts --check   # the committed evidence matches
```

After changing a project, run it without `--check`, then
`SEIKIKA_UPDATE_FIXTURES=1 cargo test -p seikika-connector-gitlab --test fleet_fixtures`.

### Replay the team's side

```sh
node examples/frontend-lint-fleet/tools/team-loop.mts               # 8 checks
```

It copies `web/checkout` into a temporary Git repository and adopts
[`team-portal/seikika.yaml`](team-portal/seikika.yaml) with the package vendored. The portal
declares two built-in connectors: the workspace connector reads `package.json` and the setup
files, and the runner runs the team's installed ESLint for its JSON report and `--print-config`.
`seikika report .seikika` then:

1. Sees **bronze**, the same level and entity id as the org report. The org rules are read from
   the team's own printed configuration. Whether CI blocks is GitLab's answer, so it is unknown
   here.
2. Applies the [raise-lint-level skill](../../packages/frontend-lint/skills/raise-lint-level/SKILL.md)'s fixes:
   - `eslint --fix` rewrites the deep imports, through the org rule's own fixer;
   - an unused variable is removed;
   - CI moves to the shared component, which blocks and keeps the report;
   - `AGENTS.md` names the lint command;
   - husky with lint-staged lints staged files.
3. Reaches **silver**. Only the bulk-suppressed `@acme/no-legacy-http` debt stands between it and
   gold, and the ratchet records the gain.
4. A later default import of a component's internals, which no fixer can rewrite, makes the
   ratchet exit 1.

### Against a live GitLab

```sh
scripts/gitlab/harness.sh up                 # GitLab CE and a runner in Docker
python3 examples/frontend-lint-fleet/acceptance-gitlab.py
```

The script runs these steps, for this fleet and the package's test fleet:

1. Seeds the projects into a new group with subgroups, as `.fleet.json` describes them.
2. Lets their pipelines run. Each seeded job keeps the committed artifacts, and fails or is
   allowed to fail as the fixture's job did.
3. Leaves one project's pipeline a commit behind (a later `[skip ci]` commit), leaves one empty,
   and closes one to the reading token.
4. Reads the group with the gitlab connector and a `read_api` group token at Reporter level.
5. Checks the records equal the committed fixtures, after mapping GitLab's ids, commit shas and
   host, and that every score matches the replay.

The last run seeded and read 26 projects, and matched all 132 records and 58 scores. CI runs it
when the GitLab acceptance job discovers `examples/*/acceptance-gitlab.py`. Its first run found
three things the fake API had hidden: Auto DevOps pipelines in projects with no CI file, GitLab
showing a closed repository as having no default branch (the connector had called it empty), and
a `[skip ci]` pipeline listed as the latest finished one. The connector and the fake API now
follow GitLab.

## Golden paths

The org report shows what to fix. The golden paths make the fix cheap for a team:

| Path | What a team adds | What it raises |
| --- | --- | --- |
| Shared ESLint job | `include: - component: …/ci-components/eslint@3.2.0` | `blocks-ci`, `measured`, `measured-current` |
| Shared config | `...acme.recommended` in `eslint.config.js` | `linter-configured`, `org-rules` |
| Org plugin under Oxlint | `"jsPlugins": ["@acme/eslint-plugin"]` | `org-rules` without ESLint |
| Bulk suppressions | `eslint --suppress-rule <rule>` | `measured-clean` now; `suppressions-paid-down` stays as tracked debt |
| Hook and agent docs | husky with lint-staged; a line in `AGENTS.md` | `guarded-before-commit`, `agents-know-the-command` |

The organization chooses how strict to be with `linterPolicy`. This example uses
`prefer-eslint`: Oxlint counts when it runs the org plugin. Biome counts as a linter but needs a
waiver for the org rules. The waiver cites the organization's own decision record
([`docs/adr/0007-companion-web-biome.md`](docs/adr/0007-companion-web-biome.md)) and expires.

## Limits

What GitLab and the linters do not say is unknown, not guessed:

- CI outside GitLab (Jenkins): `blocks-ci` is unknown and the package is unmeasured.
- A job that keeps no `--print-config`: `org-rules` is unknown. A printed configuration is for one
  file (`<package>/index.js`), so a rule turned on only for other files is missed.
- CI path filters (`rules: changes:`): the latest default-branch pipeline is read as it is. A job
  that did not run for that commit counts as not running.
- There is no central scan. A project's result is the one its own CI kept.
- Biome's `format` diagnostics count as errors, because Biome reports them at error severity.
- The live acceptance checks GitLab's side: listing, files, pipelines, jobs, artifacts, revisions
  and access. It does not check the linters, which `regen-evidence.mts` runs.

The fixture repositories keep the YAML style teams write, and are excluded from this repository's
formatter (D01M9100RE1QDDNE6ADBP92W5PS).

The design, with the gaps this example found in Seikika, is in
[docs/design/frontend-lint-fleet.md](../../docs/design/frontend-lint-fleet.md).
