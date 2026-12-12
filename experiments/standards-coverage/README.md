# Local standards coverage rehearsal

The maintainer SDLC uses this rehearsal to verify a consumer of the coverage JSON. The current pilot reads enrolled npm manifests from the report and selects standalone CSS by its own explicit path rule. It calls two existing linters directly, verifies that their returned path sets match the requested paths, and challenges each with a known violation. It writes findings to stdout. The repository policy determines adoption. [Standards coverage design](../../docs/design/standards-coverage.md)

Run from the repository root with the source-built CLI and the normal S4S report prerequisites. Use Node 24 for the pilot. Install the two pinned upstream tools in an isolated npm prefix.

```sh
pilot=$(mktemp -d)
npm install --prefix "$pilot" --no-audit --no-fund --ignore-scripts npm-package-json-lint@11.3.0 stylelint@18.1.0
seikika report .seikika --skip runner,github-actions -o json --out "$pilot/scores.json"
seikika tools coverage --report "$pilot/scores.json" --format json > "$pilot/coverage.json"
node experiments/standards-coverage/pilot.mjs "$pilot/coverage.json" "$pilot"
```

On the working tree based on `7d94674c`, all 14 maintained manifests passed six proposed npm rules. These rules cover repeated dependencies, duplicate properties, name format and the types of three fields. An in-memory manifest declaring one dependency twice across runtime and development dependencies triggered `no-repeated-dependencies`. The candidate adds a check beyond the portal's existing manifest scorecard.

Stylelint checked all 10 standalone CSS files with four rules. It reported 12 duplicate-selector findings, eight in `npm/report-ui/src/report.css` and four in `sites/good-standard-bad-standard/src/styles/site.css`. For example, the two declarations of `a.row` around lines 71 and 74 of the report stylesheet split layout properties across rules. A reviewer should decide which repeats express an intentional cascade before adopting a gate. An invalid hex color in memory triggered `color-no-invalid-hex`. The pilot targets plain CSS. Embedded Astro/Vue styles and dialect-specific preprocessors need their own parser and scope decision.

**Independent comparison.** We ran the following check against the same checkout before adding the pilot. Its output contained six passes, two warnings, one skip and one failure. The data parser identified `npm/report-ui/fixtures/s4s.json`. The analyzer grouped the package manifests with other JSON data. It has no CSS area in this revision. Its YAML warning despite the repository's Yamark setup illustrates the importance of reporting how a tool was recognized. [Tested source](https://github.com/andrewtryder/repo-standards/blob/b8f4a67f5afd3526806f8b998583f1c78811f2e9/scripts/check_code_quality_standards.py)

```sh
git clone https://github.com/andrewtryder/repo-standards.git "$pilot/rival"
git -C "$pilot/rival" checkout --detach b8f4a67f5afd3526806f8b998583f1c78811f2e9
python3 "$pilot/rival/scripts/check_code_quality_standards.py" --repo . --format json
```

A second real score run skipped `maintainer-python` in addition to the two usual connector skips. The coverage command with `--fail-on-gap` returned 1. It retained all 358 expected subjects, reported 286 evaluated, and named every one of the 72 missing Python subjects. Restoring the normal score report returned 0 with 358 evaluated. This reproduces the effect of losing a collector while the rest of the portal continues reporting.

The CLI tests exercise a disposable Git checkout, an equal-count subject substitution, skipped and unknown evidence, rule failures and waivers, source pointers, revision and portal mismatches, a compact baseline, patch scope, deep paths, ignored files, different tool roles and deterministic output. Run `cargo test -p seikika-cli --test standards_coverage`. These are functional and interoperability checks. Comparative agent productivity remains unmeasured.

## Would this have caught our missed languages?

The original trial replayed two real revisions with the v1 coverage output. The table preserves its historical observations. Run the commands against disposable clones with the indicated revisions checked out. The original Python snapshot needs no policy. For the Go replay, use this independent policy in a temporary file, to model the adoption decision before anyone reviewed Go.

```json
{"format":"seikika-coverage-policy/v1","portal":"seikika","assignments":[],"fileTypeReviewExclude":["experiments/**"]}
```

| Checkout and question | Command from that checkout | Observed result |
| --- | --- | --- |
| `5da2547d`, parent of the commit introducing Ruff. Would discovery have suggested it? | `seikika tools coverage --format json` | Ruff matched 16 Python files with zero setup signals. |
| `b7c955db`, introduction of the maintained Go SDK. Would earlier Go experiments mask adoption? | `seikika tools coverage --policy /tmp/replay-policy.json --changed-since HEAD^ --fail-on-new-type --format json` | Exit 1. The patch introduced three maintained Go files and one module. It recommended gofmt, go vet and golangci-lint on the sources and go test on the module. |
| Current working tree. Can a recommendation become a real check? | `pnpm lint:css` | The adopted rules passed all ten standalone stylesheets. The same entry point in a disposable checkout exited 1 on isolated inputs with an invalid hex color, an unknown property and a repeated property. Each run named the expected rule. |
| Current Go SDK. What should we adopt? | `gofmt -l` on the nine inventoried Go paths, then `go vet ./...` and `go test ./...` from `extensions/connectors/go` | Go 1.27.4 listed no unformatted files. Vet passed. Both packages reported no test files. Start with gofmt and go vet on the maintained SDK. Use its existing cross-language harness for behavioral evidence and add a Go test when a specific SDK behavior needs one. |

The earlier scanner returned an empty recommendation list for `extensions/connectors/go/connector.go`. Tests now introduce both Go and a catalog-unknown `.zig` into a disposable Git repository. The patch check exits 1 for both until their tooling decisions are recorded. A separate fixture promotes Go from an experiment into maintained code. Recording a decision clears the review gate while leaving the evaluated-subject count at zero.

The CSS pilot's duplicate-selector rule remains advisory. The manifest pilot and Hadolint remain adoption candidates. Dockerfile suffix matching includes `examples/infrastructure/integration/Cinc.Dockerfile`. The full report also lists Astro and Vue components. Their embedded styles need a separate parser trial.
