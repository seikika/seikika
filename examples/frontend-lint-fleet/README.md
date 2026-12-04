# Front-end lint fleet

This example shows how a front-end platform team at a large organization scores ESLint adoption
across a GitLab group, and how one repository's team, or its agent, raises its own level with the
same standard. It covers the whole fleet, not one repository, and every result comes from a real
linter run.

| Milestone | What runs | Where |
| --- | --- | --- |
| Org report | The [frontend-lint package](../../packages/frontend-lint/README.md) over a mirror of 15 GitLab projects | [`seikika.yaml`](seikika.yaml), [`fleet/`](fleet/) |
| Team loop | The same package in one repository: score, fix, ratchet | [`team-portal/`](team-portal/seikika.yaml), [`tools/team-loop.mjs`](tools/team-loop.mjs) |
| Golden path | The platform team's ESLint config, plugin and GitLab CI/CD component | [`fleet/acme/platform/`](fleet/acme/platform/) |
| Live GitLab | The mirror against a disposable GitLab CE with a read-only group token | [`acceptance-gitlab.py`](acceptance-gitlab.py), [`tools/mirror.py`](tools/mirror.py) |

The box and the tools: ESLint, Oxlint and Biome do the linting. [lint-inventory](../../npm/lint-inventory/README.md)
is a standalone tool that reads setups and reports. `mirror.py` is a jig that copies a GitLab
group's lint-relevant files and artifacts to disk. Seikika carries, scores, waives and
ratchets them.

## The fleet

`fleet/acme/` is the mirror of a GitLab group named `acme`, as `tools/mirror.py` writes it: the
lint-relevant files of each project's default branch, plus `.fleet.json` and the reports its
pipelines published. The projects cover the adoption states a real organization has:

| Project | State | Level |
| --- | --- | --- |
| `web/storefront` | The golden path: shared CI component, shared config, husky with lint-staged, `AGENTS.md` | gold |
| `platform/design-system` | pnpm monorepo, root config with a per-package override, lefthook, `CLAUDE.md` | gold (3 packages) |
| `internal/admin-console` | Vue on Jenkins; measured by the central scan | silver |
| `labs/edge-widgets` | Oxlint, loading the org plugin through `jsPlugins` | silver |
| `web/checkout` | CI `allow_failure: true`, errors, bulk suppressions | bronze |
| `mobile/companion-web` | Biome; `org-rules` waived by the organization's ADR 0007 | bronze (format errors) |
| `web/frontend-monorepo` | Turborepo: one app configured and linted in CI, a shared package configured but not in CI, two packages with nothing; the artifact is one commit old | bronze, bronze, none, none |
| `data/analytics` | Python repository; the front end is at `services/reporting/web/dashboard`, ESLint 8 with eslintrc, no CI lint; the central scan fails | none |
| `marketing/landing` | ESLint installed, never configured | none |
| `legacy/partner-portal` | jQuery, no linter | none |
| `platform/eslint-config` | The shared config and plugin, with RuleTester tests | out of scope |
| `platform/ci-components` | The shared ESLint job (`templates/eslint/template.yml`) | out of scope |
| `tools/release-bot` | A Node CLI | out of scope |
| `web/gift-cards` | Empty repository | inventory unknown |
| `data/ml-notebooks` | The audit token cannot read it | inventory unknown |

Six of fifteen front-end packages meet the adoption campaign (silver or better).

## Run it

From the repository root with the CLI built (`cargo build`), and Node 22:

```sh
target/debug/seikika validate examples/frontend-lint-fleet
target/debug/seikika test examples/frontend-lint-fleet          # 17 assertions
target/debug/seikika report examples/frontend-lint-fleet -o web --out /tmp/frontend-lint
```

The report runs lint-inventory over `fleet/` (about 0.2 seconds). With `--fixtures` it reads the
committed `fixtures/frontend-lint.ndjson` instead. Open `/tmp/frontend-lint/index.html`, then
**Scorecards → Front-end lint adoption**. Each unit's failing rules show the evidence, such as the CI line
allowed to fail or the rule a config turns off, and the fix.

### Check the evidence is real

`tools/regen-evidence.mjs` installs a pinned toolchain (ESLint 10.16.0, typescript-eslint 8.74.0,
eslint-plugin-vue 10.13.0, Oxlint 1.96.0, Biome 2.6.10, from npm on the first run, then cached).
It runs each project's own linter command against the project, as its CI job or the central scan
would. It writes the reports under `fleet/*/.fleet/` and the `.fleet.json` revisions.

```sh
node examples/frontend-lint-fleet/tools/regen-evidence.mjs --check   # the committed reports match
```

After changing a project, run it without `--check`. Then regenerate the fixture with
`node npm/lint-inventory/bin/lint-inventory.mjs scan examples/frontend-lint-fleet/fleet --fleet > examples/frontend-lint-fleet/fixtures/frontend-lint.ndjson`.

### Replay the team's side

```sh
node examples/frontend-lint-fleet/tools/team-loop.mjs               # 7 checks
```

It copies `web/checkout` into a temporary Git repository whose `origin` names the GitLab
project. It adopts [`team-portal/seikika.yaml`](team-portal/seikika.yaml) with the package
vendored, and runs `seikika report .seikika`, which runs ESLint locally. Then:

1. The checkout sees **bronze**, the same level and entity id as the org report.
2. It applies the [raise-lint-level skill](../../packages/frontend-lint/skills/raise-lint-level/SKILL.md)'s fixes:
   - `eslint --fix` rewrites the deep imports, through the org rule's own fixer;
   - an unused variable is removed;
   - `allow_failure` comes out of CI;
   - `AGENTS.md` names the lint command;
   - husky with lint-staged lints staged files.
3. It reaches **silver**. Only the bulk-suppressed `@acme/no-legacy-http` debt stands between it and
   gold, and the ratchet records the gain.
4. A later default import of a component's internals, which no fixer can rewrite, makes the
   ratchet exit 1.

### Against a live GitLab

```sh
scripts/gitlab/harness.sh up                 # GitLab CE and a runner in Docker
python3 examples/frontend-lint-fleet/acceptance-gitlab.py
```

The script runs these steps:

1. Seeds the 15 projects into a new group with subgroups.
2. Lets their pipelines publish the lint reports as artifacts.
3. Leaves one project's artifact a commit behind, and closes one project to the audit token.
4. Mirrors the group with a `read_api` + `read_repository` group token.
5. Checks every lint unit's facts and every scored level against the replay. Units measured only by
   the central scan, which GitLab does not run, are left out.

The last run took 34 seconds, including 4.7 seconds to mirror. CI runs it when `examples/*/acceptance-gitlab.py` is
discovered by the GitLab acceptance job.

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

- Config facts are read statically: imports, `extends` and quoted rule levels. A rule turned off
  for some files counts as off. A config computed at runtime can hide a rule.
- `measured-clean` uses the CI artifact when there is one. A project whose CI publishes no
  report, and which the central scan cannot run, has no measured result: `measured` fails.
- CI files are read line by line, not parsed as YAML. Block-style jobs, as teams usually write
  them, are understood, but a job written in flow style (`script: [npm ci, eslint .]`) is missed.
  The fixture repositories keep block style, and they are excluded from this repository's
  formatter (D01M9100RE1QDDNE6ADBP92W5PS).
- Biome's `format` diagnostics count as errors, because Biome reports them at error severity.
- The live acceptance checks GitLab's side: listing, sparse clone, artifacts, revisions and access.
  It does not check the linters, which `regen-evidence.mjs` runs.

The design, with the gaps this example found in Seikika, is in
[docs/design/frontend-lint-fleet.md](../../docs/design/frontend-lint-fleet.md).
