# sarif: a Seikika package

[Turn SARIF findings into a baseline](https://seikika.com/packages/sarif/).

If your tool prints SARIF 2.1.0, you can keep using it and [include it in your portal](../../docs/design/seikika-and-tools.md). The package adds three things.

- a home: a connector, a record per file, and the tool pinned under `tools:` for `seikika doctor`;
- a ratchet: a new finding, or a new file with findings, fails a pull request;
- a campaign to zero, counted from the starting point saved in the baseline.

The tool keeps its own configuration file and runs exactly as it would alone. Every record's
`command` reruns that file's check with the tool by itself, and `scripts/take-it-out.py` checks
that the counts match.

| Brings | Named |
|---|---|
| Connector | `<name>` (`builtin:runner`, `parse: sarif`) |
| Tool pin | `<tool>` at `<version>` (`seikika doctor`; `seikika tools install` runs mise, uv, pipx or pip) |
| Kind | `<kind>`: `path`, `total`, `active`, `findings`, `command` |
| Scorecard | `<name>`, one level `clean`, rule `no-findings` |
| Campaign | `<name>-zero` |

## Use it

To check two Python directories with Ruff, include the package in the consumer portal:

```yaml
include:
  - package: github:seikika/seikika/packages/sarif@<tag>   # or a path, or `seikika vendor`
    with:
      name: py-lint
      kind: PythonScript
      tool: ruff
      version: 0.14.0
      install: {pypi: ruff, mise: "pipx:ruff", aqua: astral-sh/ruff}
      command: [ruff, check, --no-cache, --output-format, sarif, --exit-zero, --, "{files}"]
      files: ["app/**/*.py", "jobs/**/*.py"]
      expectedInventory: roster.json
```

ruff's rules and ignores stay in `ruff.toml`, which ruff reads with or without Seikika. Include the
package again with another `name` and `kind` for a second tool, or for a second run of the same
tool (another semgrep rule set). Two includes of one tool declare the same pin: give both the same
`version`, `install` and `versionArgs`, and they merge into one `tools:` entry. Different values are
a `seikika validate` error naming the field.

### Check whether every enrolled file was scored

To use the optional inventory, choose a CLI with scorecard `expectedInventory` support and a package revision that exposes this parameter. The v0.3.0 CLI predates the feature. Consumers that omit the parameter can continue to use the package without a roster.

Place `roster.json` next to the consumer's `seikika.yaml`. Each ID uses the configured scorecard name and the file path relative to the runner's root. Obtain that list independently from the operator's Git policy or service registry. Generating it from the Ruff results would erase the evidence of an omitted file.

```json
{"subjects":["py-lint:app/main.py","py-lint:jobs/nightly job.py"]}
```

From the repository root, use `seikika report .seikika --baseline baseline.json --update` to establish a clean baseline, then `seikika report .seikika --baseline baseline.json --ci --verdict verdict.json` to check it.

| Change | Decision |
| --- | --- |
| Both enrolled files are clean | Coverage is complete and the baseline check passes. |
| Introduce an undefined name in the job | Coverage is complete. The baseline check fails on the lint regression. |
| Restore the job, then narrow `files` to `app/**/*.py` | Coverage is incomplete. The verdict names `py-lint:jobs/nightly job.py`; even `--update` exits 1 and preserves the baseline. |
| Restore the original selectors | Both files have scores again and the baseline check passes. |

Run the [worked example](tests/coverage.py) from a Seikika checkout with Python 3, Ruff 0.14.0 and compatible `seikika` and `seikika-connector-runner` binaries on PATH:

```sh
python3 packages/sarif/tests/coverage.py
```

The example creates a disposable consumer, vendors the package and runs the ordinary CLI for each decision above. For a Git-derived roster checked in CI, see the [maintainer portal](../../.seikika/README.md#maintained-python-inventory). The [operator CI guide](../../npm/site/src/content/docs/operators/ci.mdx) describes how coverage interacts with advisory scorecards and unknown outcomes.

| Tool | `command` | Checked here |
|---|---|---|
| ruff | `[ruff, check, --no-cache, --output-format, sarif, --exit-zero, "{files}"]` | Yes (0.14.0) |
| semgrep | `[semgrep, --config, <rules>, --metrics=off, --disable-version-check, --sarif, --quiet, .]` | Yes (1.163.0); see also [`semgrep`](../semgrep/README.md) |
| zizmor | `[zizmor, --offline, --no-exit-codes, --no-ignores, --format, sarif, .github/]` | Yes (1.32.0); see also [`github-actions`](../github-actions/README.md). Over the directory, so composite actions and `dependabot.yml` are covered; `--no-ignores` because zizmor drops ignored findings from its SARIF |
| osv-scanner | `[osv-scanner, scan, source, --offline, --format, sarif, --lockfile, "{files}"]` | Yes (2.7.1), in Seikika for Seikika as `maintainer-advisories` against a pinned RustSec snapshot ([pinned RustSec snapshot](../../docs/decisions/D01M885GT32STM506V32XKPP37G.md)); ignores live in `osv-scanner.toml`, which drops them from the SARIF |
| gitleaks, ESLint with a SARIF formatter, Checkov, trivy | Their SARIF options | Not yet |

## Parameters

| Parameter | Default | Meaning |
|---|---|---|
| `campaignStart`, `campaignEnd` | unset | Inclusive UTC dates as YYYY-MM-DD. Set the start on adoption. Changing it restarts baseline progress. |
| `campaignStatus`, `campaignOutcome` | automatic, empty | After checking a nonempty population, set the status to `ended` and record the date, result and evidence in the outcome. The scorecard still runs. |
| `name`, `kind` | required | The connector, scorecard and campaign name; the entity kind (PascalCase) |
| `tool`, `version` | required | The program and the version the standard was made with |
| `command` | required | The tool's command printing SARIF to stdout. `{files}` becomes the files matching `files` |
| `files` | `[]` | Globs of the files covered; each gets a record, clean ones included. Without it, only files with findings have records |
| `expectedInventory` | unset | Portal-relative JSON roster of expected scorecard entity IDs. The report compares this list with scored subjects. |
| `countSuppressed` | `false` | Count findings the tool's SARIF marks as suppressed (semgrep's `nosemgrep`) as violations, so a new suppression fails and the campaign pays them down too. It only sees what the SARIF carries: zizmor removes `# zizmor: ignore[...]` findings entirely, so a new ignore reads as an improvement unless the command passes `--no-ignores` |
| `install`, `versionArgs` | `{}`, `[--version]` | The tool's id per installer (`mise`, `aqua`, `pypi`) for `seikika tools install`, and how `seikika doctor` asks its version |
| `title`, `owner`, `fix`, `root` | | The scorecard's heading, owner and fix text; where the tool runs |

## Sources

- [docs/reference/runner-connector.md](../../docs/reference/runner-connector.md): the SARIF slot and the record fields
- [The box: SARIF slot](../../docs/research-log/2026-11-21-the-box-sarif-slot-take-it-out-and-the-boxs-friction.md) in the research log: ruff 0.14.0, semgrep 1.163.0 and zizmor 1.32.0 SARIF, checked

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `tool` and which tool produced findings.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/sarif/tests` and inspect the 5 fixture checks.
This check covers SARIF 2.1.0. Verify other provider versions separately.
An empty finding list alone cannot establish that every file was scanned. Check the expected inventory and suppressions.
