# Front-end lint standard

The package scores how well each front-end package in a repository, or across a GitLab or
GitHub group, is linted. It is a fitting for the box: ESLint, Oxlint or Biome does the linting,
and [lint-inventory](../../npm/lint-inventory/README.md) records how each `package.json`
directory is set up and what the linter last reported. lint-inventory works outside Seikika
and prints the same facts. This package turns those facts into levels.

| Level | Rules | What a team changes |
| --- | --- | --- |
| Bronze | `linter-configured`, `approved-engine`, `supported-version` | Add a config to the installed linter, on a supported ESLint (10 by default) with flat config |
| Silver | `blocks-ci`, `measured`, `measured-clean`, `measured-current` | Make the CI job blocking, publish its report and fix the errors |
| Gold | `org-rules`, `guarded-before-commit`, `agents-know-the-command`, `suppressions-paid-down` | Use the shared rules, add a pre-commit hook, name the command for agents and pay down bulk suppressions |

A unit is a `package.json` directory with a browser framework or bundler dependency, so a
monorepo's packages and a front end deep inside a Python repository are scored separately.
A project the inventory cannot read stays in the `-inventory` scorecard as unknown instead of
leaving the denominator.

## Evidence

Configuration shows what a team intends. The linter's own report shows the result. lint-inventory reads
the result from the strongest source available and records which one it used (`measuredBy`):

1. **`ci`**: the report the default-branch pipeline published as an artifact
   (`eslint-report.json`, SARIF, Oxlint JSON or GitLab Code Quality). The shared CI job
   publishes it.
2. **`central`**: a scan the platform team ran with a pinned toolchain.
3. **`local`**: `lint-inventory scan . --run` runs the installed ESLint in the checkout.
4. **`none`**: no result. `measured` fails, and the clean and current rules are unknown.

ESLint's bulk suppressions (`eslint-suppressions.json`) count as debt in
`suppressions-paid-down`. `eslint-disable` comments count as `inlineSuppressed`.

## Use it

Install lint-inventory (Node 22 or later) from a checkout of this repository, because it is not
published yet. Then include the package in the repository's `.seikika/seikika.yaml`:

```yaml
include:
  - package: github:seikika/seikika/packages/frontend-lint@<ref>
    with:
      command: [lint-inventory, scan, ., --run]
      orgConfig: "@acme/eslint-config"
      orgPlugin: "@acme/eslint-plugin"
      orgRules: ["@acme/no-legacy-http"]
      linterPolicy: prefer-eslint
```

Install the project's dependencies, then run `seikika report .seikika`. Commit the baseline
with `seikika report .seikika --baseline .seikika/results.json --update`, and add the same
command without `--update` to CI. The [raise-lint-level skill](skills/raise-lint-level/SKILL.md) is
the loop for an agent: score, fix the lowest failing rule, score again, record the gain.

For a fleet, mirror the group first and scan the mirror. Use
[mirror.py](../../examples/frontend-lint-fleet/tools/mirror.py) for GitLab, which collects
the latest default-branch reports too, then run `lint-inventory scan <mirror> --fleet`. The
[worked example](../../examples/frontend-lint-fleet/README.md) runs this over fifteen projects
and against a live GitLab.

### Linter policy

| `linterPolicy` | ESLint | Oxlint | Biome |
| --- | --- | --- | --- |
| `eslint-only` | All levels | Fails `approved-engine` | Fails `approved-engine` |
| `prefer-eslint` (default) | All levels | All levels: `jsPlugins` loads the org plugin | Silver, unless a waiver covers `org-rules` |
| `any-compatible` | All levels | All levels | All levels: `org-rules` passes |

Set `minEslintMajor` to the oldest ESLint major you support. The version is read from the
range in `package.json`; a range it cannot read, such as `catalog:` or `latest`, fails
`supported-version`. With `orgRules` empty, `org-rules`
passes once the config imports `orgConfig` or `orgPlugin`. With neither set, it checks only
`orgRules`.

## Verify changes to the package

```sh
node packages/frontend-lint/tests/make-fleet.mjs --check
for p in "" eslint-only any-compatible defaults; do
  seikika validate packages/frontend-lint/tests/$p && seikika test packages/frontend-lint/tests/$p
done
node --test npm/lint-inventory/test/*.test.mjs
```

`make-fleet.mjs` writes nine small projects, one per rule edge, and the fixtures lint-inventory
produces from them. Each policy, and the default parameters, has its own test portal, because one portal cannot include the
package twice over the same records. Run it without `--check` after changing lint-inventory or a
project.

## Sources

- [ESLint configuration files](https://eslint.org/docs/latest/use/configure/configuration-files)
- [ESLint bulk suppressions](https://eslint.org/docs/latest/use/suppressions)
- [ESLint formatters (JSON)](https://eslint.org/docs/latest/use/formatters/)
- [Oxlint JS plugins](https://oxc.rs/docs/guide/usage/linter/js-plugins)
- [Biome reporters](https://biomejs.dev/reference/reporters/)
- [GitLab Code Quality report format](https://docs.gitlab.com/ci/testing/code_quality/)
- [GitLab CI/CD components](https://docs.gitlab.com/ci/components/)
