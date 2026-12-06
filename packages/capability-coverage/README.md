# Capability coverage

Show which files a team's implementations evaluated. The CLI compares **committed regular files at HEAD** with execution evidence and counts each file once per team and capability. Two teams can govern the same file independently. Each team can use several tools or change runners.

The [JSON Schema](coverage.schema.json) describes the policy, input bundle and agent report. The CLI also verifies revision identity, relative paths, artifact digests and cross-record consistency.

## Declare a requirement

Save this in `.seikika/capabilities.json` at the checkout root. Commit it with the files you want covered.

```json
{"format":"seikika-capabilities/v1","requirements":[
  {"team":"platform","capability":"python-lint","files":["src/**/*.py"],"exclude":["src/generated/**"]}
]}
```

Paths are case-sensitive and repository-relative. `**/` matches zero or more directories. Use unique team/capability pairs and identifiers made of letters, digits, periods, underscores or dashes. For a new language, use `seikika tools coverage` to discover tools and review new file types. Use `seikika tools find --format json` to see explicit runner declarations and their config locations.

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

| Producer | Accepted execution evidence |
| --- | --- |
| **Qlty** | Set `provider: qlty`. Use a fresh, uncached, single-engine check and its unbaselined SARIF. Supply `{"kind":"qlty","sarif":ARTIFACT,"traces":[ARTIFACT],"verifiedFiles":["src/clean.py"]}`. The CLI correlates successful notification IDs with lint traces, engine and CLI versions and target lists. A finding proves evaluation of its file. A target alone stays `targeted`. Populate optional `verifiedFiles` only from independent evidence of the engine's effective selection for this invocation. The captured format was verified with Qlty 0.676.0 and Ruff 0.14.6. |
| **MegaLinter** | Set `provider: megalinter`. Enable JSON_REPORTER. Supply `{"kind":"megalinter","report":ARTIFACT,"descriptor":"PYTHON_RUFF","workspace":"/github/workspace"}`. Use the effective descriptor and engine from the report. The reader handles the v10.2.0 JSON reporter's per-file mode. Successful check-only rows count. Batch rows with null outcomes stay targeted. Nonzero error rows stay unresolved because the JSON can represent a tool failure. Report versions in the bundle from the pinned producer. |
| **pre-commit or direct Ruff** | Use the included hook below for a committed checkout. It captures Ruff's actual selection with the same arguments as the check, disables fixes and cache, records rule IDs and propagates lint findings. It reads the project's Ruff settings and uses `--ignore-noqa --force-exclude`. Review those options against your team's requirement. |
| **Trunk, Super-Linter, direct Rust or bespoke** | Emit `outcomes` at the point where each tool finishes, with the real runner and engine names. Preserve upstream diagnostics. A job-level pass or hook filename list supplies no per-file evaluation. Use `targeted`, `skipped` or `error` until the engine establishes completion for that file. |

`ARTIFACT` is an object such as `{"path":"output/full.sarif","sha256":"<64 lowercase hex digits>"}`. Paths are relative to the bundle directory. With an active SARIF suppression the Qlty reader counts the file as evaluated and leaves the suppressed rule out of its active findings list. Keep the native SARIF to review severity and suppressions. This release measures file-scoped checks. Leave module-only results at their native granularity.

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

The text table shows unique evaluations per implementation in parentheses. Overlapping implementations can sum to more than the covered file count. In versioned JSON, follow each requirement's `subjects[path]` entries to the run IDs in `runs`. The report includes versions, scope, status, adapter kind and the digest of the original bundle. Check `policySha256` before comparing two reports. A patch can cover only part of the full expected scope. An empty scope or missing evaluation fails the optional gate with exit 1. Invalid, stale or conflicting input exits 2. The native checks can still fail on findings when coverage is complete.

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
