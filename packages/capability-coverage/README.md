# Capability coverage

[Check which capabilities have evidence](https://seikika.com/packages/capability-coverage/).

Show which files a team's implementations evaluated. The CLI compares **committed regular files at HEAD** with execution evidence and counts each file once per team and capability. Two teams can govern the same file independently. Each team can use several tools or change runners.

The [JSON Schema](coverage.schema.json) describes the policy, input bundle and agent report. The CLI also verifies revision identity, relative paths, cross-record consistency and records the digest of each input bundle.

## Declare a requirement

Save this in `.seikika/capabilities.json` at the checkout root. Commit it with the files you want covered.

```json
{"format":"seikika-capabilities/v1","requirements":[
  {"team":"platform","capability":"python-lint","files":["src/**/*.py"],"exclude":["src/generated/**"]}
]}
```

Paths are case-sensitive and repository-relative. `**/` matches zero or more directories. Use unique team/capability pairs and identifiers made of letters, digits, periods, underscores or dashes. For a new language, use `seikika tools coverage` to inventory and review new file types. For runner setup, cite the runner configuration itself.

## Collect from an existing runner

Supply a trusted CI artifact for the exact commit. CI owns the mapping between the team's capability and its approved tool configuration. Run in a clean checkout with check-only settings. Start a fresh evidence directory per job. Preserve native reports there for diagnosis. A digest verifies the bytes you received. Authenticate the CI producer when fetching artifacts across a trust boundary.

Each `seikika-check-runs/v1` bundle has a Git `revision` and a `runs` array. Give each invocation a unique ID across all input bundles, both versions, a `scope` of `full`, `patch` or `explicit`, a `status` of `completed`, `skipped` or `error`, and a `source`. This example records one diagnostic from a bespoke tool. Replace the revision with the producer checkout's full commit ID.

```json
{"format":"seikika-check-runs/v1","revision":"<git rev-parse HEAD>","runs":[
  {"id":"imports-1","team":"platform","capability":"python-lint","provider":"custom",
   "engine":"imports","providerVersion":"2.0","engineVersion":"1.4","scope":"patch",
   "status":"completed","source":{"kind":"outcomes","subjects":[
     {"path":"src/app.py","state":"findings","rules":["unused-import"]}]}}
]}
```

Use `source.kind: outcomes` for every producer. Normalize native reports in
the producing job. A file with a finding counts as evaluated. A target or
job-level pass does not establish evaluation of a particular file. Use
`targeted`, `skipped`, or `error` when the engine did not establish
completion for that file. Preserve the native report for diagnostics and
keep file-level and module-level results at their original scope.

### Migrate native-source bundles

Direct Qlty and MegaLinter import was removed from the CLI. Existing bundles
that already carry `outcomes` keep the same format.
Export normalized outcomes from a JSON coverage report produced by the older
CLI from trusted inputs. Keep the original report and artifacts for provenance.

```sh
jq '{
  format: "seikika-check-runs/v1", revision,
  runs: [.runs[] | .source = {
    kind: "outcomes",
    subjects: (.subjects | to_entries | map(.value + {path: .key}))
  } | del(.subjects, .sourceKind, .bundleSha256)]
}' old-coverage.json > outcomes.json
```

For a local pre-commit hook, vendor this package in `packages/capability-coverage` and install the team's pinned Ruff and pre-commit on PATH. Use this hook in CI against a committed checkout. Configure a fresh ignored output directory per job. pre-commit can split a hook into batches. Pass each output bundle with its own `--evidence` argument.

```yaml
repos:
  - repo: local
    hooks:
      - id: python-lint
        name: Python lint and coverage evidence
        language: system
        entry: python3 packages/capability-coverage/ruff_receipt.py --team platform --capability python-lint --provider pre-commit --scope explicit --out .coverage-ci --
        types: [python]
```

## Publish and review

```sh
seikika tools coverage runs --evidence ci/bundle.json
seikika tools coverage runs --evidence ci/bundle.json --format json --fail-on-gap
```

The text table shows unique evaluations per implementation in parentheses. Overlapping implementations can sum to more than the covered file count. In versioned JSON, follow each requirement's `subjects[path]` entries to the run IDs in `runs`. The report includes versions, scope, status and the digest of the supplied bundle. Check `policySha256` before comparing two reports. A patch can cover only part of the full expected scope. An empty scope or missing evaluation fails the optional gate with exit 1. Invalid, stale or conflicting input exits 2. The native checks can still fail on findings when coverage is complete.

Include the package in a repository portal at `.seikika/seikika.yaml`. Run from the checkout root with the same CLI on PATH.

```yaml
include:
  - package: ../packages/capability-coverage
    with:
      evidenceCommand: [seikika, tools, coverage, runs, --evidence, ci/bundle.json, --format, ndjson]
```

Open the **Team capability coverage** scorecard in `seikika report .seikika -o web --out report`. Its evidence lists the evaluated fraction, per-implementation contributions and missing files. Use `seikika report .seikika -o json` for the same scores. The package's fixture tests run with `seikika test packages/capability-coverage/tests`.

### Collect executable-bit coverage from Super-Linter

For Super-Linter v9.0.0 with `VALIDATE_BASH_EXEC=true`, keep the normal job and its exit
status. Set `SAVE_SUPER_LINTER_OUTPUT=true` and set `SUPER_LINTER_OUTPUT_DIRECTORY_NAME`
to a fresh directory unique to this job and attempt. Check that the directory is absent
before starting. Collect after the action, including on lint findings. In the producing job:

```sh
python3 packages/capability-coverage/super_linter_receipt.py "$SUPER_LINTER_OUTPUT_DIRECTORY_NAME/super-linter" \
  --workspace /github/workspace --revision "$GITHUB_SHA" --provider-version 9.0.0 \
  --team ops --capability executable --scope patch > bash-exec.json
seikika tools coverage runs --evidence bash-exec.json --fail-on-gap
```

Supply the exact revision checked out by the action (including a PR merge commit), its
container workspace path and the actual selection mode. Only import artifacts from that
trusted job. Worker files do not embed the Git revision. Archive the bundle alongside the
original output. This importer reads the worker results, the selected-file roster and the
completed lane exit status. An ignored shell library stays skipped, a permission finding
counts as evaluated, and missing or unrecognized output fails collection. Other lanes
require their own evidence semantics.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `evidenceCommand` and files covered by each requirement.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/capability-coverage/tests` and inspect the 3 fixture checks.
This check covers seikika-check-runs/v1. Verify other provider versions separately.
A completed run can still report findings. Treat missing or stale run IDs as a gap in coverage.
