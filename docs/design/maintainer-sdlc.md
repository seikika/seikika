# Maintainer SDLC (Layer 1): Building Seikika Itself

*Status: describes practice as of 2026-11-20 (M0–M4 done); design review added 2026-11-24 (D01M87PSM9YQGGW3YQ5X4XCJP63). Layer 1 of [the four SDLC
layers](../sdlc.md). Design rationale for speed and testing lives in
[developer-velocity.md](./developer-velocity.md) and [verification.md](./verification.md); this
document is how maintainers, mostly agents in harnesses, actually work.*

---

## 1. Conclusion

A maintainer agent can take a milestone from [v1-spec.md](../v1-spec.md) §3, implement it, and
*prove* it is done without a human checking by eye, because every exit criterion is an executable
check:
- the Python reference model is the oracle for derived state;
- the parity script compares `seikika validate` against the reference validator;
- the acceptance scripts exercise each milestone on real Postgres, OpenFGA and a browser;
- CI runs all of it.

The inner loop takes seconds, so this stays cheap enough to run after every change.

Use the [correctness testing guide](./correctness-testing.md) to choose tests
and assess the evidence for high-consequence behaviors.

## 2. The loop

| Step | What the maintainer does | Tooling |
|---|---|---|
| **Orient** | Read [AGENTS.md](../../AGENTS.md), [decisions.md](../decisions/README.md) and the milestone in [v1-spec.md](../v1-spec.md) §3 | `CLAUDE.md` → `AGENTS.md` |
| **Plan** | Turn exit criteria into checks *before* coding: a test, an acceptance-script step, or a reference-model case | §4 |
| **Build** | Small changes in a crate of the [workspace](../v1-spec.md) §4 | `pnpm build` prepares embedded UI assets for `cargo build`, which warns when their sources changed since |
| **Test** | Unit and integration tests, the differential tests, the relevant acceptance script | §4 |
| **Review** | `cargo fmt --check`, `cargo clippy -D warnings`; read your own diff | CI |
| **Design review** (`design-review`) | For a change readers see: story probes, then a blind panel of three auditors over two reference portals, until the stop rule holds (D01M87PSM9YQGGW3YQ5X4XCJP63) | `report-ui` (`npm run probe`), [design-audit](./design-audit.md) |
| **Record** | Results in [research-log/](../research-log/README.md), one file per entry; decisions in [decisions.md](../decisions/README.md); spec status in v1-spec §3 | Working rules in AGENTS.md |
| **Ship** | Open a focused PR against current `main` and merge after checks (D01M8BGV74Y3HZ8FGVER94F2JXG) | GitHub Actions |
| **Rehearse CI** | `python3 scripts/ci-local.py start`, then `wait`. It runs the ci.yml jobs your change selects, against HEAD merged into the base, and leaves out only what needs GitHub, Docker or another operating system. `start --failed` after a committed fix builds the job again, then repeats what failed. It also repeats earlier steps whose files in `RUNNER_TEMP` changed since, and after `stop` or a full disk it runs what the round had not reached. `ready` says just before a push whether the base moved since. The docs site's job of pages.yml runs too. A session that runs as root repeats two tests as `nobody`, because they return early for root. Scale-gate instruction counts vary by about 1% between CPUs, so a result close to its 2% limit needs CI's own run | [`scripts/ci-local.py`](../../scripts/ci-local.py) |
| **Monitor** | CI on every push; the scale budget and acceptance jobs catch regressions | `.github/workflows/ci.yml` |
| **Improve the loop** | A daily retrospective fixes what cost sessions the most time | [maintainer-retrospectives.md](./maintainer-retrospectives.md), `mise run retro:evidence` |

Before committing, maintainers run Open Code Review locally against a candidate built from the Git index. They resolve findings and record the reviewed base and result trees in the commit message. Run `seikika report .seikika/commit-review --all` to inspect the evidence for HEAD. [Workflow and commands](../../packages/local-code-review/README.md)

The required UI job tests report refresh state with `node --test npm/report-ui/scripts/portal-requests.test.mjs`.
Run `node npm/report-ui/scripts/portal-regression.mjs` after building the embedded UI and installing
Playwright Chromium to verify catalog focus, animation, and federation with local fixtures.
The browser clock triggers refreshes without waiting for the live poll interval.
Check live readiness on rollout using the [Cloudflare runbook](../../examples/cloudflare-containers/README.md#verify-a-rollout).

### Tooling for each maintained language and file format

When a change introduces a language or file format into maintained code, its author records a tooling review in `.seikika/coverage.json`. The reviewer checks which paths it covers, the actual commands used in CI, and what failure they catch. Consider formatting, lint or static analysis, behavior tests, and dependency or security checks where applicable. Reuse an existing harness when it exercises the relevant behavior. Name any open gap and its owner, or explain why a check is unnecessary for that scope. For example, CSS needs a parser that catches an invalid declaration, while the Go connector needs a protocol test that exercises the SDK. A data or generated format can cite its validator or producer.

Run `seikika tools coverage --changed-since BASE --fail-on-new-type` with the PR merge base. CI prints the first path and fails for an introduced type without a recorded review. Experiments remain in the inventory. Their existing extensions do not satisfy the maintained-code review when an SDK later adopts them. Use the full inventory when auditing older languages. The gate verifies that a decision exists. The named check and a known failing input establish that it works. [Decision](../decisions/D01M8S8BAVV7VKJRV6QS87YZ5SA.md) · [Coverage policy](../../.seikika/coverage.json) · [Report contract](./standards-coverage.md)

## 3. Measured loop (4 vCPU container, warm caches)

| Action | Time |
|---|---|
| Rebuild after editing `seikika-derive` | 2.1 s |
| Rebuild after editing `seikika-api` | 1.4 s |
| `cargo test` (all crates, 930 tests, needs `SEIKIKA_OPENFGA_BIN`; 2026-12-06) | 98 s |
| `cargo nextest run` (the same tests, in parallel across binaries; 2026-12-06) | 50 s |
| `seikika test examples/reference-portal` (20 expectations + `.fga.yaml`) | 0.2 s |
| `cargo clippy --all-targets -D warnings` | 4.7 s |
| `scripts/m4-acceptance.sh` (Postgres, OpenFGA, three connectors, Chromium) | 7.9 s |
| `pnpm build` (embedded UI and offline report) | 8.9 s |
| `pnpm check:ui` (every UI package's types and bundles) | 38 s |
| `pnpm --filter @seikika/astro-report check` (`report-ui` alone) | 17 s |
| `pnpm storybook:build` (172 stories) | 5.4 s |
| `node scripts/probe.mjs storybook-static --filter <story>` (one story × 4 views) | 4.4 s |
| `pnpm storybook:probe` (172 stories × 4 views = 688 checks; 4 workers) | 290 s |
| `node scripts/smoke.mjs` in `report-ui` (hosted portal, offline report, docs site) | 57 s |
| `pnpm docs:build` (Starlight site and Storybook; the sandbox and federation checks reuse their last result while their inputs are unchanged) | 15 s; 25 s when the checks rerun |
| `pnpm check:browser-waits` | 0.1 s |

The UI rows were measured on 2026-12-04, and the `docs:build` row on 2026-12-06
([research log](../research-log/2026-12-06-docs-build-cache-and-sandbox-clock.md)). The story probe has regressed from 33 s for 53 stories: it
now checks 3.2 times as many story views, and each view takes 2.7 times as long (0.42 s against
0.16 s). While editing one view, probe its stories with `--filter` and leave the full run to CI. This is
the kind of regression D44 waits for; probing only the stories a change affects is the candidate,
and it is not built.

`cargo test` runs each test binary in turn, and four of them take 56 s of its 98 s. Locally,
`cargo nextest run` (cargo-nextest 0.9.152: `cargo install --locked cargo-nextest@0.9.152`) runs
them side by side and gives the same results. CI still runs `cargo test`. Cargo never deletes the
executables and incremental sessions an edit replaces; after a long session,
`python3 scripts/clean-target.py` keeps the newest of each (it freed 8.0 GB of a 22 GB target).

To measure a change under load, build with `cargo build --profile quick -p seikika-cli`. It optimises
as a release build does, without link-time optimisation. Publish numbers from a release build only.

The workspace has 13 crates. The deferred velocity tooling (hakari, affected-test selection, result
caching) comes back only when these numbers regress (D44, [developer-velocity.md](./developer-velocity.md)).

## 4. The check pyramid

| Level | Check | Proves | Command |
|---|---|---|---|
| Unit | Crate tests (CEL conversion, lazy lists, CODEOWNERS parsing, hub coalescing, DSL conversion, JWT verification) | Local behaviour | `mise run test:rust` (`cargo test`); one crate with every feature: `mise run test:rust:crate CRATE`; some crates with their test binaries side by side, after `mise run build` and without doc tests: `mise run test:rust:quick CRATE... [--only NAME]`, which fails when no test has that name; the ignored tests that need Postgres, on a throwaway server: `mise run test:postgres [NAME]` |
| Line coverage | One record per package: each crate in `CRATES` in `scripts/rust_coverage.py` (`seikika-secrets`, `-expr`, `-model`, `-derive`, `-connect-core`, `-org`: crates whose own tests need no Postgres, OpenFGA, network or tool on PATH, D01M96Z5JVK381Y9S8H89TM7NRJ), the infrastructure standards package, and each npm package the `node --test` suites load | Which counted lines in that package ran; a crate counts only its own `src/` lines under its own tests | `python3 scripts/rust_coverage.py` (outside CI it prints its last records while no file that these tests read has changed; `--fresh` measures again), `python3 scripts/py_coverage.py`, `node scripts/js-coverage.mjs` |
| Contract | JSON Schemas for manifest, connector and executor messages; golden protocol transcripts | Wire formats | `seikika validate`, `tools/validate.py` |
| Parity | `seikika validate` vs `tools/validate.py` on 25 accept/reject cases | Validator equivalence | `mise run check:parity` (`scripts/validate-parity.py`) |
| **Differential** | Rust pipeline output byte-identical to `tools/reference.py` (P2) | Derived-state semantics | `cargo test -p seikika-derive` |
| Property | Generated portals: arrival order never changes the derived output (P1); merged fields, provenance, relations and scores equal an oracle computed from the records (P3) | Derived-state semantics beyond the reference portal | `cargo test -p seikika-derive --test properties`; explore further with `PROPTEST_CASES` and `PROPTEST_RNG_SEED` |
| Authorization | Reference `.fga.yaml` through the Authorizer; DSL converter vs `fga model transform` | Model semantics | `cargo test -p seikika-authz` |
| Connector | Conformance kit against each in-image connector | Protocol behaviour | `seikika connector test` |
| GitHub connector integration | Real GitHub connector over stdio and HTTP against a seeded Emulate instance | GitHub response mapping, stateful refresh and authentication | `npm --prefix scripts/github-emulate test` |
| Connector smoke | Real github, git-files and SCIM connectors feeding `seikika serve` on the in-memory store; derived outputs byte-identical to the reference. No Postgres or OpenFGA, so it runs locally in about a minute; not in CI, which runs the full M4 path | Connectors end to end | `scripts/m4-connectors-smoke.sh` |
| Acceptance | One script per milestone, on real Postgres 16, OpenFGA, connectors and Chromium (M5 needs none of them) | Exit criteria | `mise run acceptance:m2` … `acceptance:m5` (`scripts/m2-acceptance.sh`, `m3-…`, `m4-…`, `m5-…`) |
| Fuzzing | cargo-fuzz targets in `fuzz/` for input Seikika does not control: a manifest file through `validate_manifest`, CEL through compile, check, analysis and evaluation, and a connector's ingest body through `parse_batch` and `partition` | No panic, sanitizer error, timeout or out-of-memory on any input | `cargo +nightly fuzz run TARGET` in `fuzz/`; ClusterFuzzLite fuzzes them on pull requests that reach one (`.github/workflows/fuzz.yml`, not a required check) |
| Scale | 100k entities / 2M relations / 100 rules ≤ 10 s | Budget §10.4 | `cargo run --release -p seikika-derive --example scale` |
| Format | Tracked `.yaml` and `.yml` match Yamark's fixed point (D97) | One style for embedded objects | `mise run check:yaml` (`yamark format --check`) |
| Stylesheets, npm manifests and front-end code | `pnpm lint:files` checks standalone CSS, maintained package manifests and, with ESLint (`eslint.config.mjs`), the npm workspace's TypeScript, Vue and JavaScript in the Git inventory, including local additions. Frozen connector experiment manifests are excluded. ESLint violations that predate it are in `eslint-suppressions.json`; `pnpm lint:js` runs ESLint alone. | CSS declaration errors, repeated npm dependencies, and new ESLint errors or stale suppressions fail CI's native lint coverage step. |
| Go connector SDK | In `extensions/connectors/go`, run `gofmt -l . ../tests/sources/catalog.go`, `go vet ./...`, `go vet ../tests/sources/catalog.go` and `go test ./...`. | The Go job requires a clean format check. The cross-language behavior suite is documented in [connector verification](../../extensions/connectors/verification.md). |
| Build output | Hosted UI and offline report assets | CI builds both from source and checks that Git ignores them | CI `ui` job |
| Types and freshness | Shared Vue kit, hosted UI, report and package catalog | Astro documents and embedded assets are current | `mise run check:web`, `mise run build:ui` (`pnpm check`, `pnpm build`) |
| Story probe | Every UI story across both fixtures and viewports, in light and dark | No serious accessibility violation, sideways scroll, or script error. A failure names the probe line and Playwright's last steps; with `--failures DIR` (CI: `SEIKIKA_PROBE_FAILURES`, uploaded as `probe-failures`) it leaves a screenshot per failing view | `mise run storybook:build`, `mise run storybook:probe` |
| Browser waits | Every tracked browser script | A launch reads `PLAYWRIGHT_CHROMIUM_EXECUTABLE`. No `count()`, `allTextContents()` or other non-waiting read between an action and the next wait, where it can read the page the action left; poll with `waitForCount` from `npm/report-ui/scripts/browser-wait.mjs` | `mise run check:browser-waits` |
| Standards | Seikika for Seikika scorecards over crates, docs, CLI and MCP, gated by the CI ratchet | Scorecard fixtures pass and improvements are recorded in the baseline | `mise run seikika:check`; `mise run seikika:report` [runs the ratchet locally](../../.seikika/README.md#run-it) |

Each row is recorded with its result in [research-log/](../research-log/README.md) when a milestone
closes.

**Above the pyramid: DX Benchmarks** ([dx-benchmarks.md](./dx-benchmarks.md),
D01M82X2K0DYWTCA23MQJ4CKR0Z). The pyramid proves Seikika behaves as specified. A DX Benchmark
asks whether that specification helps the agents that use it. Fresh agents do lifecycle work on
open-source forks, with Seikika and with its strongest alternative, against a bar set before the
run. They aren't run on every change: they cost 0.5M–1.3M tokens each, so run one when a claim
needs proving or a release changes what a benchmark measured. Each benchmark measures one or more
of the four SDLC layers, and the catalog in `.seikika/benchmarks/` is scored by
`maintainer-benchmark`. They are the most effective way we have found to smooth Seikika's rough
edges: every one so far has produced fixes.

### GitHub connector test proposal

Add a maintainer check for the central portal's GitHub ingestion path. Start a pinned Emulate
GitHub service on an ephemeral loopback port with synthetic users, private repositories and a
GitHub App. Send NDJSON refresh commands to the built `seikika-connector-github` binary. Make
fixture changes through Emulate's REST API so a follow-up refresh must read the new state. Run
the check in its own `github-connector` CI job on pull requests and pushes to `main`.

| Scenario | Acceptance criterion |
|---|---|
| Scoped repository refresh | Reports the requested repository's archive status, default branch protection and direct admin, plus `not_found` for an unknown ID. |
| CODEOWNERS refresh | Reads `.github/CODEOWNERS` before the root and `docs/` files. Removing the preferred file changes the next refresh. A repository without CODEOWNERS returns `not_found`. |
| GitHub App authentication | Signs a JWT with an ephemeral key, exchanges it for a selected-repository installation token and uses the token to read private content. Emulate refuses access outside the installation. |
| Invalid token | A 401 produces an acknowledged, failed command with zero records. |

Emulate 0.14.0 lacks `GET /orgs/{org}/repos`, the three App inventory reads used by the connector
(`GET /orgs/{org}/installations`, `GET /user/installations/{id}/repositories` and `GET /apps/{slug}`),
and a public way to seed workflow history. Its collaborator list also ignores `permission` and
`affiliation` filters, so the Emulate tests seed only direct admins. The reference portal mock
supplies organization, App inventory and workflow responses. Recheck these gaps when upgrading Emulate.

Run the check from the repository root with Node 24 and the pinned Rust toolchain. The test
opens only a loopback listener and uses no external credentials, Postgres or OpenFGA.

```sh
cargo build --locked -p seikika-connector-github
npm --prefix scripts/github-emulate ci --ignore-scripts
npm --prefix scripts/github-emulate test
```

### Merge checks

Require the Actions check `merge-readiness` on `main`. It succeeds when every CI job
passes, including the Scorecard ratchet in `rust`. Require CodeQL's separate `analyze`
check as well. These names stay stable as individual CI jobs change.

Main has a merge queue (D01MAZK36GAHJ0DWJ3SCNVX4NP3). When your pull request is green, add it to the queue with
**Merge when ready**. You need not update the branch when main moves, only when it conflicts. The queue
puts your change on top of main and of the entries ahead, runs `ci.yml` on that commit, and merges it when
`merge-readiness` passes. A failure removes the entry and leaves the pull request open. Two separately
valid edits can add the same mise task in different parts of `mise.toml`, so Git can combine them without a
conflict and mise can still reject the result. [Incident #513](https://github.com/seikika/seikika/issues/513)

An administrator sets this in the `PRs required` ruleset:

| Setting | Value | Why |
|---|---|---|
| Require merge queue | On | |
| Merge method | Merge commit | Keeps the commits that a long branch is reviewed by |
| Build concurrency | 2 | Two rounds fit the runners |
| Minimum and maximum pull requests to merge | 1 and 1 | The publishers read each push to main as one approved merge |
| Require all queue entries to pass required checks | On | |
| Status check timeout | 120 minutes | A round can wait for runners |
| Require branches to be up to date before merging | Off | The queue tests the merge itself |

A pull request, and its entry in the queue, runs only the gated jobs its changes can affect
(D01M96TKCBNA3SX4678JFVTJXWF).
The `changes` job runs `mise run check:ci-changes HEAD^1`, and its log names the file that selected
each job. `merge-readiness` accepts a job skipped as unaffected. When GitHub finds no runner for one of the
Windows and macOS builds, `embedded-ui-second-try` runs those builds once more, and `merge-readiness`
takes its result instead. If that finds no runner either, rerun the failed jobs later. The whole-repository jobs (`rust`,
`rust-rehearsals`, `rust-self-portal`, `rust-workspace`) always run, and main runs every job. Run
`mise run check:ci-changes` before you push to see what your branch will run. A new job in
`ci.yml` must be classified in `scripts/ci-changes.py`; `mise run test:ci-changes` fails until it is.
The Release workflow does not run on pull requests, and CodeQL, like `ci.yml`, cancels a pull
request's superseded run. The image rehearsal lists `mise.toml` among its trigger paths, so its own
`changes` job runs `mise run check:workflow-changes .github/workflows/image-rehearsal.yml HEAD^1`
and builds the two-architecture archives only when the change reaches `min_version`, the tool pins
or a task the rehearsal runs. A new task or an edit to another task skips it.

In the Nov 26 sample, 8 of 24 main CI runs were cancelled and all eight had zero recorded
jobs. That is consistent with GitHub replacing a pending run when another push reaches the
same concurrency group. The CodeQL jobs on the docs-only PRs #129 and #130 took 20m 00s and
19m 50s respectively. Keep the full scan on pull requests and main while measuring the
merge gate with these check names.
[Concurrency behavior](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) ·
[PR #129 scan](https://github.com/seikika/seikika/actions/runs/45868142640/job/140076257160) ·
[PR #130 scan](https://github.com/seikika/seikika/actions/runs/45868710248/job/140078202540)

## 5. Local prerequisites

From the repository root, run `mise trust` and `mise install` after installing mise 2026.11.14 or later.
The repository's [mise config](../../mise.toml) uses the Rust version and components from
`rust-toolchain.toml` and selects Node 24 and Python 3.13 to match CI. Use an activated mise
shell or run commands with `mise exec --`.

`scripts/check-generated.sh` also checks the lists that a person keeps and a new part must join: a server
module in `architecture.json`, a published artifact in `distribution.json`, a connector's record kinds in
the example portals, and an MCP tool or command in the consumer checks. It names the missing entry
(friction #908).

After building the CLI and connectors, set up the pinned tools for `scripts/check-generated.sh`
and the shell tests from the repository root.

```sh
setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"
```

The script can start before mise is installed. It installs mise from its pinned GitHub release,
sets up the Python environment with PyYAML and the pinned Ruff, and runs `seikika doctor`. The
assignment propagates setup failures. When setup succeeds, `eval` puts the build, tools and
Python environment on `PATH` and exports the same mise and scanner settings as CI.

If a tool cannot be downloaded, setup exits 1 and names it, so the `eval` above does not run. The
other tools are still installed. Run `eval "$setup"` to use them. Checks that need the missing tool
can still fail or report `unknown`.

**Cloud sessions and other networks that refuse mise's version host.** By default `mise run TASK`
first installs every missing tool in `mise.toml`, and fails when the network refuses
`mise-versions.jdx.dev`, as a Claude Code cloud session's does. Install the tools another way
(`scripts/ci-tools.sh <bin-dir> TOOL…`, pip, npm), put them on `PATH`, and tell mise not to install
anything, as CI's `mise-tasks` action does with `MISE_OFFLINE=1`,
`MISE_TASK_RUN_AUTO_INSTALL=false` and `MISE_TRUSTED_CONFIG_PATHS`. To set it once for the machine,
write `~/.config/mise/config.toml`:

```toml
[settings]
offline = true
not_found_auto_install = false
trusted_config_paths = ["/path/to/seikika"]

[settings.task]
run_auto_install = false
```

With these settings, `check:shell`, `test:shell`, `check:yaml` and `test:open-code-review` ran in
0–5 s in a cloud session; with mise's defaults, `check:yaml` failed after 19 s (friction #429).

**Disk budget.** A cloud session has a fixed disk allowance, and Cargo's incremental artifacts
grow with every branch built: one long session reached 15 GB in `target/debug/incremental`
before builds failed with "No space left on device" (friction #525). Where disk is tight, build
with `CARGO_INCREMENTAL=0`, as CI does; test-only rebuilds cost no noticeable time without it.
Rust test binaries in `target/debug/deps` can accumulate even with incremental compilation off
(friction #539). `scripts/check-generated.sh` and the `build:rust`, `test:rust`, `test:rust:crate` and
`lint:rust` tasks therefore run `python3 scripts/clean-target.py --when-low` before Cargo. With less
than 10 GB free and no Cargo running, it removes the outputs that an edit replaced. With less than
2 GB left after that, it stops and says why, because Cargo would blame the linker (friction #911).
To free disk earlier, run `python3 scripts/clean-target.py` once Cargo is idle; `--dry-run` lists
what it would remove.

The checks are mise tasks, so AGENTS.md and CI name the same task
([task-runners.md](./task-runners.md), D01M94XJB5Q7H95Y1S8HVWW5G2P). `mise tasks ls` lists them with
their descriptions, and `mise run check` runs the fast ones before a push. The command each task
runs still works alone. The §4 table gives the task next to the command where there is one.

The checkout generates the hosted portal and offline report before compiling the Rust binary.
Release builders run the same frontend build and package the resulting assets. [Embedded asset build decision](../decisions/D01M8EXN6P8HX02R74DA9X6MS0C.md)

The [mise workflow](../../.github/workflows/mise.yml) installs the toolchain with an empty
Rust home and no Actions cache. Pull requests and pushes to main use the minimum supported
mise version. The weekly run uses the newest stable version to catch upstream changes. It
checks the Rust and pnpm pins, runs formatting and the frozen frontend install, and verifies
that cargo-dist still plans the CLI and workspace connector archives for every release target.

| Tool | Used by | Note |
|---|---|---|
| Rust, Clippy and rustfmt | Build and workspace checks | The Rust pin stays in `rust-toolchain.toml` (D46) |
| The `wasm32-unknown-unknown` Rust target | `pnpm docs:build` and `mise run check:connector-sandbox` | Run `rustup target add wasm32-unknown-unknown`. The site's data scripts check for it and print that command |
| OpenFGA and its `fga` CLI | Authorization tests, M3–M4 acceptance | The tests find `openfga` on `PATH`. The acceptance scripts need `SEIKIKA_OPENFGA_BIN="$(mise which openfga)"` |
| Python and uv | Reference model, parity, mock GitHub, SCIM feeder | Sync the reference requirements before running the oracle |
| Yamark, actionlint, zizmor, Ruff, Scorecard and OSV-Scanner | YAML and repository scorecard checks | Fetch the pinned RustSec snapshot with `scripts/ci-tools.sh <dir> rustsec-osv` when running the offline scan |
| Node and pnpm | Embedded UI, Astro builds, UI stories and probes | Run `mise exec -- pnpm install --frozen-lockfile` and `mise exec -- pnpm build` before compiling the CLI or server from source. For browser checks, run `mise exec -- pnpm --filter @seikika/astro-report exec playwright install chromium` |
| cargo-dist | Release planning | Run `mise exec -- dist plan` |
| Postgres 16 | M2–M4 acceptance | Install the system package separately. The scripts create a throwaway cluster |

For the maintainer test stage, require the OpenFGA integration tests locally as CI does.
With mise activated, run:

```sh
SEIKIKA_REQUIRE_OPENFGA=1 cargo test --locked -p seikika-authz -p seikika-api -p seikika-serve
```

The reference requirements have hashes for Linux x86-64 with Python 3.13. Install them in a virtual environment and use its Python for parity checks.

```sh
mise exec -- uv venv --allow-existing --python 3.13 .venv
mise exec -- uv pip sync --python .venv --require-hashes examples/reference-portal/tools/requirements.txt
mise exec -- .venv/bin/python scripts/validate-parity.py
```

See the [mise adoption decision](../decisions/D01M8BJDPAP97XH4AQSQCN1C0X2.md).

## 6. Standards

- **Every claim is checked.** No "should work": a test, an acceptance step or a measurement backs
  each statement in a commit or document.
- **The reference model leads.** Semantics change in `tools/reference.py` and the expectations
  first; the Rust implementation follows until the outputs are identical.
- **Decisions are logged, never rewritten** ([decisions.md](../decisions/README.md)).
- **No time estimates** (D25). Measurements of the software are welcome.
- **Commits are small and scoped**, so parallel agents rarely conflict.

The self portal ratchets ShellCheck warnings and errors and shfmt formatting for
maintained shell scripts. CI also runs the Bats suite. See the
[shell standard](../../packages/shell/README.md) and the
[decision](../decisions/D01M8DJJTZ4JPBHYDS7VN9TV21J.md).

## 7. Implemented vs. planned

| Capability | State |
|---|---|
| Workspace, pinned toolchain, fmt/clippy gates | ✅ |
| Reference-model differential tests, parity, conformance kit | ✅ |
| Acceptance scripts M2–M4, scale budget, UI freshness in CI | ⚠️ First observed 2026-11-20: acceptance had never run (no Postgres 16 on the runner; fixed); the scale budget fails on 2-vCPU runners (24.4 s vs 10 s; open decision). See the [research log](../research-log/2026-11-20-ci-observed-on-github-for-the-first-time.md) |
| Acceptance for M5 | ✅ `scripts/m5-acceptance.sh` (no network, no Postgres) and `scripts/gitlab-acceptance.sh` (a real GitLab), both in CI |
| Acceptance for M6 | Planned with that milestone |
| Property tests over generated portals (P1–P13 beyond the reference portal) | ⚠️ P1 and P3 built (`crates/seikika-derive/tests/properties.rs`, proptest, fixed seed and 128 cases in CI); P4–P6 and P9–P12 planned ([verification.md](./verification.md)) |
| Deterministic simulation | Deferred (D44) |
| Velocity tooling (hakari, affected tests, result cache) | Deferred until the loop regresses (D44) |

## Releasing (D90)

The TypeScript release adapter delegates version planning, npm dependency propagation and
changelog generation to the Changesets SDK (D01M8NNYKJCWHW1N18TD6501SAF). Node 24 runs
the source in the same environment as the existing pnpm build. Maintainers approve the versions in the rolling Version Packages PR (D01M8N848MN5YH2V3HP6WZP08N3).

1. Add changesets on feature branches. Review the accumulated package versions and changelogs.
2. Merge Version Packages to release its changed lanes after green main CI. The portable
   lane tags the exact commit after registry smoke and image rehearsal. The npm lane uses
   its own manifest versions and trusted publisher. See the [release guide](../RELEASING.md).
3. `.github/workflows/release.yml`, generated by `dist` from `dist-workspace.toml`, does the rest.
   It carries hand patches (job-level permissions, SHA-pinned installers, stable-tag dispatch, the image job), which
   `allow-dirty = ["ci"]` keeps: `dist plan` no longer compares the file to the generator, and
   `dist generate` would drop the patches, so reapply them after regenerating. Yamark does not
   format it (D98).
   - builds `seikika` and each connector as its own app for Linux, macOS and Windows;
   - writes shell and PowerShell installers;
   - attests every artifact;
   - publishes a GitHub release.
4. After the release is announced, `custom-image` (one of dist's `post-announce-jobs`) calls
   `.github/workflows/image.yml`. It builds `ghcr.io/<owner>/seikika:<version>` from that release's
   Linux archives, plus checksum-verified OpenFGA, and attests it. A `release: published` trigger
   would never fire: dist creates the release with `GITHUB_TOKEN`, and events from that token start
   no workflows. `gh workflow run image.yml -f tag=v<version>` rebuilds the image for an existing tag.
5. Consumers stop compiling: `actions/report` takes `seikika-version: <version>` and downloads
   verified binaries.

**Checks:**
- Every action in both workflows is pinned to a commit SHA through `github-action-commits` in
  `dist-workspace.toml`.
- Verify an artifact with `gh attestation verify <file> --repo <owner>/seikika`.

## Sources

- Measurements and acceptance results: [research-log/](../research-log/README.md) (the M0–M4 entries and the
  [maintainer loop timings](../research-log/2026-11-20-maintainer-loop-timings.md)).
- Milestones and exit criteria: [v1-spec.md](../v1-spec.md) §3; properties §11.3.
- CI: [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml); acceptance scripts in
  [`scripts/`](../../scripts).
- GitHub integration dependency and route coverage in [Emulate v0.14.0](https://github.com/vercel-labs/emulate/tree/v0.14.0/packages/%40emulators/github/src).
- The repository's own scorecards for this layer: [seikika-for-seikika.md](./seikika-for-seikika.md).
