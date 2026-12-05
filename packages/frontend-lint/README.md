# Front-end lint standard

The package scores how well each front-end package in a repository, or across a GitLab group,
is linted. It is a fitting for the box. ESLint, Oxlint or Biome does the linting and prints its
own report and configuration. Connectors the portal already runs read those facts, and this
package turns them into levels. It ships no tool of its own: every fact comes from the tool
that owns it (D01M92HY0RPCR5Q727VFXCT775B).

| Level | Rules | What a team changes |
| --- | --- | --- |
| Bronze | `linter-configured`, `approved-engine`, `supported-version` | Add a config to the installed linter, on a supported ESLint (10 by default) with flat config |
| Silver | `blocks-ci`, `measured`, `measured-clean`, `measured-current` | Make the CI job blocking, keep its report and fix the errors |
| Gold | `org-rules`, `guarded-before-commit`, `agents-know-the-command`, `suppressions-paid-down` | Use the shared rules, add a pre-commit hook, name the command for agents and pay down bulk suppressions |

A unit is a `package.json` directory with a browser framework or bundler dependency
(`frontendDeps`). A monorepo's packages, and a front end deep inside a Python repository, are
scored separately. A project the reading token cannot open stays in the `-inventory` scorecard
as unknown, instead of leaving the denominator.

## Where each fact comes from

| Fact | In a checkout | Across a GitLab group |
| --- | --- | --- |
| Packages, their dependencies and engines | workspace connector: `package-json` records | gitlab connector: `package-json` records from the repository tree |
| Config, hook, agent and suppression files, and what they mention | workspace connector: `file` records with `counts` | gitlab connector: `file` records, `read` and `counts` |
| The linter's result, per package | runner: the linter's JSON report, rolled up by `units` | gitlab connector: the report artifact of the default branch's latest job |
| Rules switched on | runner: the linter's `--print-config`, `per: unit` | gitlab connector: the job's printed-configuration artifact |
| Whether CI blocks, and whether the result is current | not known in a checkout (`blocks-ci` is unknown) | GitLab's job `allow_failure`, status, and the pipeline's commit |

The roll-up is Seikika's. A file's findings count for the deepest package directory above it.
A config, hook or agent file governs every package at or below its directory. A report that
lists clean files (ESLint JSON) scores only the packages it linted. An issue-only report (GitLab
Code Quality, SARIF) scores every package under the directory it ran in.

What these sources cannot tell is unknown, not guessed:

- CI on another system, such as Jenkins: `blocks-ci` is unknown and the package is unmeasured.
- A CI job that keeps no printed configuration: `org-rules` is unknown.
- CI path filters (`rules: changes:`): the latest default-branch job is read as it is.
- A range that is not semver (`catalog:`, `workspace:*`): `supported-version` is unknown.

ESLint's bulk suppressions (`eslint-suppressions.json`) count as debt in
`suppressions-paid-down`, per package; a root file governs every package below it.

## Use it in a repository

Declare the workspace and runner connectors and include the package in
`.seikika/seikika.yaml`. [team-portal/seikika.yaml](../../examples/frontend-lint-fleet/team-portal/seikika.yaml)
is the complete file, with the setup-file globs and counts. Its core is:

```yaml
connectors:
  - name: lint-files
    package: builtin:workspace
    runtime: in-image
    config: {root: ., repo: true, units: [package.json], packages: ["**/package.json"], files: [...], counts: {...}}
    records: [repo, package-json, file]
  - name: lint
    package: builtin:runner
    runtime: in-image
    config:
      root: .
      jobs:
        - {name: eslint, command: [npx, --no, --, eslint, ., --format, json], parse: eslint, units: [package.json]}
        - {name: print-config, command: [npx, --no, --, eslint, --print-config, "{unit}/index.js"], parse: print-config, per: unit, units: [package.json]}
    records: [eslint, print-config]
include:
  - package: github:seikika/seikika/packages/frontend-lint@<ref>
    with:
      project: acme/web/checkout # the id the fleet report uses
      orgConfig: "@acme/eslint-config"
      orgPlugin: "@acme/eslint-plugin"
      orgRules: ["@acme/no-legacy-http"]
      linterPolicy: prefer-eslint
```

Install the project's dependencies, then run `seikika report .seikika`. Commit the baseline
with `seikika report .seikika --baseline .seikika/results.json --update`, and add the same
command without `--update` to CI. The [raise-lint-level skill](skills/raise-lint-level/SKILL.md) is
the loop for an agent: score, fix the lowest failing rule, score again, record the gain.

## Use it across a GitLab group

Declare the gitlab connector with a `repository` section and the package's gitlab parameters
(`source: gitlab`, `projectRecord: project`, `results: gitlab`, `resultRecord: lint`,
`configRecord: lint-config`). [tests/seikika.yaml](tests/seikika.yaml) is a complete portal.
The token needs `read_api` on the group. The connector reads each project's tree and the
artifacts the default branch's latest pipeline kept. The shared CI job keeps
`eslint-report.json` and one `eslint-config.json` per package. The
[worked example](../../examples/frontend-lint-fleet/README.md) runs this over fifteen projects,
and against a live GitLab.

### Linter policy

| `linterPolicy` | ESLint | Oxlint | Biome |
| --- | --- | --- | --- |
| `eslint-only` | All levels | Fails `approved-engine` | Fails `approved-engine` |
| `prefer-eslint` (default) | All levels | All levels: `jsPlugins` loads the org plugin | Silver, unless a waiver covers `org-rules` |
| `any-compatible` | All levels | All levels | All levels: `org-rules` passes |

`supportedEslint` is a regex over `eslint@<range>`; the default accepts ESLint 10 and later. With
`orgRules` set, `org-rules` passes when the printed configuration turns each one on. With
`orgRules` empty, it passes once `package.json` declares `orgConfig` or `orgPlugin`. With
none of the three set, it passes.

## Verify changes to the package

```sh
for p in "" eslint-only any-compatible defaults local; do
  seikika validate packages/frontend-lint/tests/$p && seikika test packages/frontend-lint/tests/$p
done
cargo test -p seikika-connector-gitlab --test fleet_fixtures
node examples/frontend-lint-fleet/tools/regen-evidence.mts --check
```

`tests/fleet/` holds eleven small GitLab projects, one per rule edge. `fixtures/gitlab.ndjson` is
the gitlab connector's reading of them through a fake GitLab API; `fleet_fixtures` fails when it
is stale, and `SEIKIKA_UPDATE_FIXTURES=1` rewrites it. Each policy, and the default parameters,
has its own test portal, because one portal cannot include the package twice over the same
records. `tests/local/` scores a small checkout through the workspace and runner connectors;
its fixtures come from a real ESLint run, and `regen-evidence.mts --check` fails when they are
stale.

## Sources

- [ESLint configuration files](https://eslint.org/docs/latest/use/configure/configuration-files)
- [ESLint bulk suppressions](https://eslint.org/docs/latest/use/suppressions)
- [ESLint formatters (JSON)](https://eslint.org/docs/latest/use/formatters/)
- [ESLint command line (`--print-config`)](https://eslint.org/docs/latest/use/command-line-interface)
- [Oxlint JS plugins](https://oxc.rs/docs/guide/usage/linter/js-plugins)
- [Biome reporters](https://biomejs.dev/reference/reporters/)
- [GitLab Code Quality report format](https://docs.gitlab.com/ci/testing/code_quality/)
- [GitLab CI/CD components](https://docs.gitlab.com/ci/components/)
- [GitLab jobs API (`allow_failure`, artifacts)](https://docs.gitlab.com/api/jobs/)
