# Seikika for Seikika

*The portal Seikika maintainers run on this repository. Design and findings:
[docs/design/seikika-for-seikika.md](../docs/design/seikika-for-seikika.md).*

Seikika catalogues its own crates, docs, scripts and tests, the CLI commands and MCP tools it promises,
and scores each against one [SDLC layer's](../docs/sdlc.md) standard. It runs on a laptop or in CI:
no Postgres, no OpenFGA, no network.

| Scorecard | Layer | Kind | What it raises |
|---|---|---|---|
| `maintainer-crate` | 1. Maintainer | Crate | Crate docs, tests that pass, clippy, public-API docs, function size and complexity, unwraps |
| `maintainer-sdk-docs` | 1. Maintainer | SdkDocs | Public entry points, item and prop comments, links, and package references. New SDKs must reach gold |
| `maintainer-writing` | 1. Maintainer | ProseFile | [Vale profiles](../docs/design/writing.md) for readers, maintainers and agents. New files start clean. Warnings and errors ratchet per file |
| `maintainer-docs` | 1. Maintainer | Doc | Links resolve, the SDLC layer is named, design docs have a status banner and sources |
| `maintainer-benchmark` | 1. Maintainer | Benchmark | A declared question and readable artifacts, a registered comparison method, and published results with follow-up |
| `operator-cli` | 2. Operator | Command | Operator commands have help, are documented and are run by a script or test |
| `user-cli` | 3. User | Command | Read commands have help, structured output (`-o json`) and are exercised |
| `user-mcp` | 3. User | McpTool | Tools are described and annotated, inputs described, documented, and contract-tested over MCP |
| `maintainer-ci-security` | 1. Maintainer | Workflow | actionlint clean; no high zizmor findings; least-privilege token; actions pinned to SHAs; then no medium findings and no write tokens on risky triggers; then zizmor-clean |
| `maintainer-ci-reliability` | 1. Maintainer | Workflow | Main not stuck red; workflow still enabled; first-try fail rate ≤ 20/10/5% (silver and gold over at least 10 runs); failures visible; job timeouts |
| `maintainer-ci-speed` | 1. Maintainer | Workflow | Superseded runs cancelled; p90 ≤ 15 min |
| `maintainer-action-deps` | 1. Maintainer | ActionDependency | Each third-party action is SHA-pinned in every workflow that uses it |
| `maintainer-module-coupling` | 1. Maintainer | Module | Rust and npm cycles, forbidden edges, private imports, and fixed deployment links |
| `maintainer-rust-coverage` | maintainer | Crate | llvm-cov line coverage summed on the crate. Silver means every counted line ran |
| `maintainer-py-coverage` | maintainer | StandardPackage | coverage.py line coverage summed on the standards package. Silver means every counted line ran |
| `maintainer-js-coverage` | maintainer | PackageJson | Node test-runner line coverage for each npm package CI already runs. Silver means every counted line in that package ran |
| `maintainer-testing` | maintainer | TestingContract | Behavior specifications, test paths and CI discovery |
| `review-testing` | advisory | TestingContract | Current agent review of risk coverage, oracles and execution |
| `public-contract` | maintainer | PublicContract | A surface users build on has a specification, a decision on how it may change, decided behavior and tests that compare it with a past release |
| `review-public-contract` | advisory | PublicContract | Current independent review of the promise, the listed behavior and the tests |
| `observable-behavior` | maintainer | ObservableBehavior | What users can see is promised, hidden or unstable, and a CI test fails when it changes |
| `meta-rule` | all (our standards) | Rule | Fix text; tested; decided and both outcomes on fixtures; evidence; no nested loops; readable; at gold, tests pin both outcomes, evidence names what failed and the fix names a place. New rules must reach bronze |
| `meta-scorecard` | all (our standards) | Scorecard | Tested; no empty level; fixtures reach two levels; every rule tested. New scorecards must reach bronze |
| `meta-kind`, `meta-field`, `meta-connector` (`PortalConnector`) | all (our model) | Kind, Field, PortalConnector | In fixtures and tested, described, fields described; populated, described, has a shape; records mapped, fixtures, freshness, refreshable (D79) |
| `meta-assessment`, `meta-rubric` | all (our judgement) | Assessment, Rubric | Suggestions and a named assessor, then cited findings, then cited reasons; rubrics described and used, then guided, one question per criterion, short, within a verdict budget and asking nothing a rule could decide, then discriminating (D80, D01M8XJEK8YFTC5R51AKQA6P33X, D01M8Y571ZWW2ETYM027VJ8N5AX) |
| `meta-track`, `meta-campaign` | all (our programs) | Track, Campaign | Tracks described with a scorecard, then a linked goal, then few open campaigns; campaigns in a track, described and dated, then bounded, then a milestone when long |
| `health-campaign` | advisory | Campaign | A campaign past its end and the grace period is re-dated, removed or closed. Reads the date, so it never gates |
| `meta-portal` | all (our standards graph) | Portal | The root of the graph: scorecards and rules are scored, then every family is scored and no rubric sits under a judged parent, then re-judging the portal fits its verdict budget (D01M8Y571ZWW2ETYM027VJ8N5AX) |
| `review-scorecard`, `review-crate`, `review-rubric`, `review-portal` | advisory | Scorecard, Crate, Rubric, Portal | Coding agents' assessments against the rubrics in the meta package and `standards/`, stored in `assessments/`: fresh, no failing criterion, every reason cited, no doubts. Rules are judged as parts of their scorecard and `rubric-quality` judges every rubric once, itself included; assessments are not reviewed. `portal-quality` asks the root question over `seikika assess brief portal:seikika` (D01M8XJEK8YFTC5R51AKQA6P33X, D01M8Y571ZWW2ETYM027VJ8N5AX). Never gate (D79, D80) |
| `review-sdlc-stage` | advisory | SdlcStage | Independent of the stage's declared status, reviews whether an agent can complete the stage and verify its exit |
| `maintainer-skill` | 1. Maintainer | Skill | Spec-valid frontmatter; description says when, in third person; then a short procedure with an example and a body budget; then limits, eval cases, and no hidden text or hardcoded secrets. New skills must reach bronze |
| `maintainer-connector` | 1. Maintainer | Connector | Described, config documented, speaks stdio or remote; then named kinds, snapshot and not-found (push-only exempt), a unit test; then CI runs it and no hardcoded secrets. New connectors must reach bronze |
| `maintainer-dependency` | 1. Maintainer | Dependency | Bounded registry requirement; then one version in the lockfile; then a shared dependency is declared in the workspace. New dependencies must reach bronze |
| `maintainer-agent-doc` | 1. Maintainer | AgentDoc | One source of instructions whose links resolve; then a test command and a 500-line ceiling; then a pointer at the decision log and no secrets or hidden characters. New files must reach bronze |
| `maintainer-package` | 1. Maintainer | PackageJson | Named, private or versioned, bounded registry ranges; then a lockfile and a check script; then a description, `engines.node`, and `npm ci` in CI. New manifests must reach bronze |
| `maintainer-schema` | 1. Maintainer | JsonSchema | Draft 2020-12, an absolute id, a description; then a title and the compiler loads it; then local `$ref`s only. New schemas must reach bronze |
| `maintainer-example` | 1. Maintainer | Example | A heading and resolving links; then a command that checks the example; then a pointer at the design. New write-ups must reach bronze |
| `maintainer-plugin` | 1. Maintainer | Plugin | The 1.0.0 plugin schema and legal skill paths; then `mcp.json` and a one-token stdio command; then no secret header, path escape or hardcoded secret. New packages must reach bronze |
| `maintainer-site` | 1. Maintainer | SitePage | A title, a description and resolving links; then in the sidebar and not a draft; then no secret shape. New pages must reach bronze |
| `maintainer-supply-chain` | 1. Maintainer | Repository | Dependabot, code scanning and a security policy; then CODEOWNERS covers CI; then the code-scanning action is pinned. New repositories must reach bronze |
| `maintainer-repo` | 1. Maintainer | Repository | The lowest counted scorecard, with unknown rules excluded. New repositories must reach bronze |

The benchmark-authoring portal owns the proposal calibration checks. Its
collector reads repository-wide evidence from the checkout root. Run
`seikika report .seikika --tree --skip runner,github-actions -o web --out /tmp/seikika-tree`
to inspect its scores alongside the maintainer report. The rationale for this
boundary is in the [component portal assessment](../docs/design/component-portals.md).

## Maintained Python inventory

The `maintainer-python` scorecard checks its scored subjects against [maintained-python.json](maintained-python.json). Git supplies every tracked Python path outside the top-level archived `experiments/` tree. CI checks the committed roster against Git, checks which enrolled paths Ruff selects with its repository configuration, and compares per-file findings with native Ruff output. Run `python3 .seikika/maintained-python-inventory.py --check-ruff` from the checkout root to diagnose a file excluded by Ruff even though it has a clean scorecard record.

After staging an enrollment, rename or retirement, regenerate the roster from the repository root and review the diff:

```sh
python3 .seikika/maintained-python-inventory.py > .seikika/maintained-python.json
git diff -- .seikika/maintained-python.json
```

If the report names a missing file that still belongs in scope, repair the selector or collector. Regenerate the roster when the approved Git inventory changes. The report’s coverage row records the roster path and SHA-256 digest.

## Layout

| Path | Holds |
|---|---|
| `seikika.yaml` | The portal, policies, connectors, MCP instructions and the `include` list |
| `standards/<topic>.yaml` | One topic's kinds, the scorecards that score them, and their rubrics (for example `cli.yaml`: `Command`, `McpTool`, `operator-cli`, `user-cli`, `user-mcp`) |
| `campaigns.yaml` | Tracks and time-bound campaigns over those scorecards ([campaigns.md](../docs/design/campaigns.md)) |
| `fixtures/`, `tests/` | Curated fixtures and the standards' own tests (`seikika test .seikika`) |
| `contracts/` | [Public contracts](../docs/design/public-contracts.md): the surfaces we can't change alone and what users can see on them |
| `testing/` | [Functional correctness contracts](../docs/design/correctness-testing.md) and their test evidence |
| `sdlc/`, `assessments/` | The stages of the four SDLC layers (D87) and agents' assessments (D79) |
| `results.json` | The ratchet's baseline, generated by `--update` |
| `STANDARD.md` | Every scorecard's rules and fixes, the packages' parameters, the campaigns and the commands, generated by `seikika report .seikika -o standard` (CI checks it is current; regenerate, don't edit) |

The [meta-scoring package](../packages/meta-scoring/README.md) supplies the catalog and
review scorecards. Seikika for Seikika also describes the starter and reference portals so
their fixture evidence is visible. Its review campaign covers Seikika's own definitions.
The rubric campaign, `sharpen-rubrics`, judges each rubric once, which covers every assessment written with it.

A new standard goes in its topic's file, or a new file in `standards/`, which the glob picks up.
`seikika validate .seikika` names the file and pointer of any problem (D95). Connectors stay in
`seikika.yaml`, because one connector's sources can't be split across files.

`results.json` is generated: never edit it by hand, and never merge it by hand. On a rebase
conflict, take upstream's copy, then regenerate it:

```bash
git checkout --ours .seikika/results.json   # during a rebase, "ours" is upstream
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json --update
git add .seikika/results.json
```

After OpenSSF greening (or any improvement to `maintainer-openssf`), commit that same `--update`
command so rust CI does not fail `REPORT_RESULT: stale`. Record live OpenSSF scores with the
**runner** first (Scorecard installed; do not `--skip runner` for that pass), then rewrite the CI
baseline under `--skip runner,github-actions` as above.

Before pushing edits to `.github/workflows/*.yml` (except `release.yml`, which cargo-dist owns),
run `yamark format` on the touched files so `yamark format --check` in rust CI stays green.

The site's copy of the report isn't committed: the pages workflow generates it for each commit
(D01M7YAXH89ZJQ7Q4HP77NMHBX8). To preview it locally with the same pinned linters CI uses, run
`scripts/regen-site-report.sh` (actionlint 1.7.12 via `scripts/ci-tools.sh`, `zizmor==1.32.0`, then
`doctor` and `report … -o web --out npm/site/.generated`). A bare `seikika report … -o web` without
those tools on `PATH` writes `unknown` for ci-lint rules and diverges from the pages build.

## Run it

Run `mise run seikika:check` for local validation and fixture tests. The first run installs
the CLI and connectors pinned in [mise.toml](../mise.toml). Use
`SEIKIKA_SOURCE=1 mise run seikika:check` to test an unreleased change.

For everyday reports and assessments, run `mise install`, `pnpm install --frozen-lockfile`
and `python3 -m pip install --require-hashes -r scripts/requirements-report.txt` in a Python
environment. Put Cargo on PATH for metadata. The first run uses authenticated `gh` with
Actions read access to download the internal connector. The Maintainer connector workflow
builds it weekly from the pinned release commit on main. Setup checks the workflow origin
and archive digest and reuses the binary under `target/local` while its checksum matches.

```bash
mise run seikika:report
mise run seikika:assess -- --queue --limit 5
python3 scripts/local.py assess brief page:overview
python3 scripts/local.py assess findings
```

To see connector times, run `mise run seikika:report -- --timings`. The first local
report or read-only assessment saves Open Code Review file selection and rule match
counts under `target/local`. Subsequent runs hash file contents, ask OCR to rescan
small edits and check winning rules again. New or removed paths, OCR configuration
changes and broad edits trigger a full scan. Assessment refresh, CI and source builds
do not use this cache.

The local view skips the connectors listed in `vars.local_skip`, including coverage and
SDK docs, so it can run without compiling Rust. Only refresh an assessment after reading
its evidence again. CI, baseline updates and the full reports below use the checkout build.
Set `SEIKIKA_SOURCE=1` on either mise task to use that build locally.

```bash
seikika report .seikika --skip runner,github-actions               # ~1 s: every scorecard, with evidence for failing rules
seikika report .seikika                               # ~2 min: also cargo test, clippy and the MCP trace per crate
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json          # the ratchet (CI adds --ci)
seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json --update # record an improvement; commit it
seikika report .seikika --skip runner,github-actions -o html --out report.html            # one page to publish
seikika report .seikika --skip runner,github-actions -o web --out report                  # element, JSON, and that page; a host fills the slots
pnpm check:coupling                                # architecture gate and evidence
scripts/self-portal.sh serve                        # live portal on :8090 (API, MCP, UI)
seikika test .seikika                                 # the standards' own tests, over the curated fixtures
seikika assess brief scorecard:seikika/user-mcp --portal .seikika --skip runner,github-actions   # brief your agent
seikika assess check .seikika --skip runner,github-actions                       # validate assessments/: fresh, stale, missing
```

`seikika` here is `target/debug/seikika` (connectors are found next to it). Run `pnpm install --frozen-lockfile` from the checkout root before a live report. The SDK documentation check uses the workspace's TypeScript and Vue tools. The ratchet needs
`zizmor` 1.32.0 (`pip install zizmor==1.32.0` or `pipx install zizmor==1.32.0`) and
`actionlint` 1.7.12 (`scripts/ci-tools.sh <bin-dir> actionlint`, the same pin as CI) on the
`PATH`; without them their rules are `unknown` (reported, not compared) and `--ci`/`--update`
refuse to run. For the site report preview, prefer `scripts/regen-site-report.sh`, which installs
both. `github-actions` needs `GITHUB_TOKEN` and changes over time, so it is skipped in the ratchet.
CI fails when anything gets worse than `.seikika/results.json`, and when an improvement hasn't been
recorded in it.

## Reuse self-portal measurements

For several consumers at the same clean revision, follow the
[coverage pilot](../docs/design/evidence-admission.md#run-the-pilot-locally).
Install PyYAML from the [pinned requirements](../examples/reference-portal/tools/requirements.txt)
alongside the tools above. `mise run evidence:rust` and `mise run evidence:self` each
take a new output directory outside the checkout. The debug-only pilot stages Rust, Python
and JavaScript coverage plus Python and shell lint results. Keep that directory
private. Scope the path and digest to the same checkout and job. Discard the files afterward.

With `serve` running, any agent can use it:

```bash
seikika score crate:seikika-derive --url http://127.0.0.1:8090 --as maintainer
seikika scorecard maintainer-crate --rule fully-documented --url http://127.0.0.1:8090 --as maintainer   # a work list with evidence
seikika refresh crate:seikika-derive --url http://127.0.0.1:8090 --as maintainer   # reruns that crate's tests + clippy
seikika mcp --url http://127.0.0.1:8090 --as maintainer                             # stdio MCP for an agent harness
```

To register it in an MCP client (for example Claude Code's `.mcp.json`), use the stdio bridge:
`{"mcpServers": {"seikika-self": {"command": "target/debug/seikika", "args": ["mcp", "--url", "http://127.0.0.1:8090", "--as", "maintainer"]}}}`.

## How it works

| Connector | Records | How | Refresh |
|---|---|---|---|
| `workspace` ([commands](../docs/reference/workspace-connector.md)) | `crate`, `doc`, `file`, `repo`, `dependency`, `package-json`, declared data kinds | Cargo metadata and Rust syntax, text patterns, npm manifests, YAML and JSON | Runs the requested kind's job and filters by external ID |
| `workflow-inventory` ([package](../packages/github-actions/README.md)) | `workflow`, `action-ref` | Workflow files and external actions | Reads the selected workflows |
| `maintainer` ([crate](../crates/seikika-maintainer-facts), internal artifact) | `skill`, `connector`, `agent-doc`, `plugin`, `standard-package`, `json-schema`, `example`, `site-page`, `doc-conventions` | Facts only this repository reads: one record per `SKILL.md`, `seikika-connector-*` crate, `AGENTS.md` and its aliases, plugin, standard package, JSON Schema, example write-up and docs page, and each Markdown file's status banner, Sources section and decision ids ([workspace-debundling.md](../docs/design/workspace-debundling.md) §3.5) | Re-reads one of them |
| `seikika-assessments` ([crate](../crates/seikika-connector-assessments), declared by the core) | `assessment`, `finding` | The assessment files under `.seikika/assessments/` and the other assessment directories, checked against this portal's rubrics | Re-reads one assessment |
| `tokei` ([crate](../crates/seikika-connector-tokei), from the [languages package](../packages/languages)) | `language`, `code-unit` | The tokei library over the checkout: lines of code, comments and blanks per language, and per crate, npm package, standard package, plugin and the repository, added to the core's Language and Unit under `tokei` | Recounts and returns the named languages or units |
| `surfaces` (the runner binary) | `command`, `mcp-tool`, `ui-page` | Runs `seikika describe` and discovers UI pages | Reruns jobs for the requested record kinds |
| `sdk-docs` (the runner binary) | `sdk-docs` | Runs the [SDK documentation check](../scripts/sdk-docs.mjs) including Rustdoc | Reruns the check |
| `meta-signals` (the runner binary, from the meta-scoring package) | `portal`, `scorecard`, `rubric` | Runs [`seikika-meta-signals`](../crates/seikika-meta-signals) on `.seikika`: text heuristics over rubric criteria, criteria every assessment passes, the meta rule that gates each fact, and the meta cards' committed levels | Reruns it |
| `ci-lint` (the runner binary) | `zizmor`, `actionlint` | Runs both linters over `.github/workflows` and `actions/`; one record per file, clean ones included | Reruns them |
| `github-actions` (the github binary) | `workflow-runs` | Run history per workflow on `main` from the GitHub API: fail rate, re-runs, failing streak, p90 time | Re-reads it |
| `runner` ([crate](../crates/seikika-connector-runner)) | `test`, `clippy`, `mcp-calls`, `cli-calls` | Runs `cargo test -p`, `cargo clippy -p` per crate, and [direct MCP and CLI assertions](../crates/seikika-maintainer-facts/examples/execution/user_contracts.rs) against the same fixture servers | Reruns one crate's jobs |

Connectors report raw facts (every function with its length and complexity, every undocumented
public item); the manifest's scorecards set the thresholds. `fixtures/` is a trimmed snapshot of
this repo with hand-made runner results, and `tests/standards.test.yaml` pins what each rule means.

## Internal obligations

Use the [inventory and comparison procedure](obligations/README.md) to separate measured failures, missing evidence and outstanding decisions.

## Review repository onboarding

The standards track includes [repo-adoption](../packages/repo-adoption/README.md).
Read `portal:seikika` for the implementation decision. The starter and reference
portals are separate examples that this checkout describes. Their operators
must review them with their own inventories.

From the checkout root, use the same tools as the self report. Collect current
evidence before changing a verdict.

```sh
seikika resolve --records > /tmp/seikika-inventory.ndjson
seikika assess brief portal:seikika --portal .seikika --rubric repo-adoption-review --skip runner,github-actions
seikika assess check .seikika --rubric repo-adoption-review
seikika report .seikika --skip runner,github-actions -o json | jq '.scores["repo-adoption"]["portal:seikika"]'
```

Reconcile the programming files in each unit with checks on the same source.
Include experiments when they are in the language inventory. The maintained
Python roster and the npm lint job each cover a smaller population. Use
`scripts/language-checks.py --records` for the five specialist checks and
`SEIKIKA_LANGUAGE_RESULTS` with `scripts/lint-language-files.mjs` for frontend
results. Review remaining paths with their language tools. A finding counts
as an evaluation. A missing job, skipped path or unmatched unit stays open.

The assessment records which revision and checks the reviewer saw. Review
again after a change to workspace membership, exclusions, tool inputs or
the delivery path even if the portal hash still matches. Reproduce the
CODEOWNERS regression from the CI pilot and confirm the repair against
the original baseline. Keep unresolved defects in their own scorecards.
