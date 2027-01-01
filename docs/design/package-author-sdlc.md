# Package Author SDLC: Shipping Standards, Connectors and the Binaries They Need

*Status: design, 2026-11-20 (D87); distribution decided (D90, resolving Q16); second-package
checklist added 2026-11-21 (§6). Adds a fourth SDLC layer, the **package author SDLC**, to the
maintainer, operator and user SDLCs ([sdlc.md](../sdlc.md)). It revises
[packages.md](./packages.md), which treated a package as data alone. Every layer's stages are now
catalogued and scored in Seikika for Seikika (`.seikika/sdlc/`, scorecards `sdlc-stage`, `sdlc-layer`
and `review-sdlc-stage`).*

---

## 1. Conclusion

**[packages.md](./packages.md) was blind to binaries.** A package that ships GitHub Actions
standards is not just YAML:
- **Connector binaries:** its records come from them (`workspace` parses workflows; `runner` runs the
  linters).
- **Upstream tools:** its rules need zizmor 1.32.0 and actionlint 1.7.12 at pinned versions.
- **Seikika itself:** it needs a Seikika binary, which today nobody can install: every consumer,
  including our own `actions/report`, compiles the workspace from source.

Three couplings make the gap structural:

| Coupling | Today | Consequence |
|---|---|---|
| **Connectors ↔ core crates** | In-image connectors are `builtin:<name>`, crates in this repository | Only maintainers can write an in-image connector. Operators and package authors can only push remotely |
| **Seikika ↔ source builds** | No releases, installers or image | Every repository rebuilds Seikika (minutes on a cold runner). Packages can't name a Seikika version to test against |
| **Packages ↔ tools** | zizmor and actionlint are installed by hand (CI steps and README prose) | A package can't say what it needs, so its rules come out `unknown` (D70) on a machine without them |

**Recommendations:**
1. **A fourth layer, the package author SDLC** (§2). It follows the maintainer SDLC until *test*,
   then forks:
   - its test runs against **released** Seikika versions and platforms, not the workspace;
   - it ends in **distribute** and **adopt**, not merge.
2. **Release Seikika (maintainer/release) with `dist`.** It produces per-platform archives, shell
   and PowerShell installers, and GitHub attestations. Operators can use mise to install the
   archives. We also ship cargo-binstall metadata and a container image (§3.1).
3. **Decouple connectors from core by making the protocol the product** (§3.2):
   - **builtin** (shipped in the image);
   - **executable** (any language, released by its author, pinned by digest per platform);
   - **WASM component** (one sandboxed artifact; the long-term default for third-party in-image
     connectors);
   - **remote** (works today).

   The conformance kit is the gate for all four.
4. **Packages declare their tools; installers install them** (§3.3; refined by
   D01M800DHD0Z1RTPH7CM46GZS3B, [tool-installation.md](./tool-installation.md): one pin, an id per
   installer, and `seikika tools install --via mise|uv|pipx|pip`). Seikika never downloads zizmor
   itself. It checks versions and reports missing ones (`seikika doctor`). A package emits a
   `mise.toml` fragment with pinned, checksummed tools, and CI uses the same file.
5. **Score the SDLCs** (§4). `.seikika/sdlc/` declares each layer's stages, with their exit criteria,
   commands, checks, status and gaps. The first run confirmed the critique: `maintainer/release`,
   `package-author/package` and `package-author/distribute` were **missing**. Since then all three
   have checks. The catalog lists what is still open for each stage.

## 2. Four layers

| Layer | Who | What they ship | To whom | Ends in |
|---|---|---|---|---|
| 1. Maintainer | This repository's maintainers and agents | Seikika: binary, image, builtin connectors, schemas, SDKs | Everyone below | A **release** |
| 2. **Package author** (new) | Anyone, inside or outside a company: a platform team, a vendor, us | Packages: standards as data, connector artifacts, tool requirements | Operators and other authors | A **distributed, attested package** |
| 3. Operator | Platform teams running a portal | A portal: manifest plus image | Users | A **deploy** |
| 4. User | Developers and agents building on a portal | Apps, agents, CI checks | Their own users | Their own release |

**Why a separate layer:** a package author is neither a maintainer nor an operator.
- **Not a maintainer:** they can't change Seikika's crates and must work against released
  versions.
- **Not an operator:** they don't run a portal; their consumers do, across a fleet.
- **Their loop:**
  - **author → build-connector → test** looks like a maintainer's;
  - **package → distribute → adopt** looks like a library publisher's.

  The fork is at *test*. A maintainer tests the whole system at one commit; a package author tests
  one package against a *matrix* of Seikika releases and platforms, plus the consumer's `plan`.

**We are package authors too.** Our own standards (the GitHub Actions, crate and meta scorecards,
D70–D80) should leave S4S as packages (packages.md §7). Our builtin connectors should be released the
way any author's would, so maintainers live in the package author SDLC as well.

## 3. Binaries

### 3.1 Seikika itself (maintainer/release)

Popular CLIs offer five or so install paths. What each costs us:

| Channel | Mechanism | Cost to us | Notes |
|---|---|---|---|
| GitHub Releases (binary download) | `dist` builds per-platform archives with checksums | Generated workflow | The source for every channel below |
| `curl \| sh`, PowerShell | `dist` installers | None beyond `dist` | |
| Homebrew | `dist` writes a formula to our tap | A tap repository | `homebrew-core` later, by request |
| npm | `dist` npm installer, or the platform-package pattern (one package per os/cpu, selected by `optionalDependencies`; esbuild, Biome, turbo) | npm trusted publishing | For TS-builder users; known lockfile pitfalls when lockfiles lack other platforms (npm/cli issues) |
| cargo-binstall | `[package.metadata.binstall]` pointing at release assets | Metadata only | Rust users |
| mise | One GitHub backend alias per release app | Keep the starter config in sync with the recommended release | Checksums and GitHub attestation verification |
| aqua registry | Register the release archives upstream | A registry PR per format change | Checksums, cosign and SLSA verification |
| apt / rpm | `cargo-deb` or nfpm plus a hosted repository | A repository host and signing key | Defer until asked; the image covers servers |
| Container image | `ghcr.io/<org>/seikika:<version>` with attestations | Image workflow | Charter G1: operators build `FROM` it |

`dist` generates all of this from `Cargo.toml` metadata, attestations included
(`github-attestations = true`).
- **The risk:** the latest release we found is 0.30 (September 2025).
- **The mitigation:** the generated workflow is ours to keep if upstream stalls.

**What the release unlocks:**
- `actions/report` downloads a pinned binary instead of compiling;
- packages can declare `seikika: ">=0.3 <0.5"` and test against it;
- federation's fleet rollout stops costing a Rust build per repository.

### 3.2 Connectors outside core

The connector protocol is already language-neutral:
- NDJSON over stdio, or long-poll for remote connectors;
- message schemas in `crates/seikika-model/schema/connector-messages.schema.json`;
- `seikika connector test` exercises any executable.

The coupling is in **resolution**: `package: builtin:<name>` is the only way to name an in-image
connector.

| Form | How it's referenced | Built by | Isolation | When |
|---|---|---|---|---|
| **builtin** | `builtin:workspace` | Maintainers, in the image | Process | Today |
| **executable** | `github:acme/seikika-connector-jira@1.2.0`, with per-platform assets and SHA-256 in `seikika.lock` | Any author, any language (`dist`, GoReleaser, …) | Process; the D40 executor isolation (Unix user, scrubbed environment) applies | Next: the smallest change that frees operators and authors |
| **WASM component** | `oci://ghcr.io/acme/jira-connector@sha256:…` (one artifact for every platform) | Any language with a WASI 0.2 toolchain | Deny-by-default capabilities: the host grants only the network hosts and paths the connector declares | Later: answers Q12 for third-party code; Wasmtime is the mature host (Extism declined the component model) |
| **remote** | `runtime: remote`, pushes to `/v1/ingest` | Anyone, anywhere | Network boundary | Today |

**What makes them first-class:**
- `seikika connector new <lang>` scaffolds a connector;
- the Rust SDK (`seikika-connect`) is published to crates.io;
- thin TypeScript and Python SDKs follow, since the protocol is small.

The conformance kit is the **only** gate for the executable and WASM forms. A package that ships a
connector must pass it in its own CI against each supported Seikika release.

### 3.3 Upstream tools (zizmor, actionlint, …)

| Option | For | Against |
|---|---|---|
| Seikika installs tools itself | One command | Rebuilds aqua or mise inside Seikika: per-platform URL templates, checksums, signature checks. Sprawl (D45) |
| Bundle tools inside connector artifacts | Self-contained | Redistribution and licensing per tool; stale copies; enormous artifacts |
| **Declare, and let mise or aqua install (recommended)** | aqua's registry already covers the common tools, verified by checksums, cosign and SLSA; mise uses aqua and records URLs and checksums in `mise.lock`; one file serves laptops, CI (`mise-action`) and the image's Dockerfile | Two tools for consumers to know of; tools outside the registry need a `github:` backend entry |

A package declares, for example:
```yaml
tools:
  zizmor: {version: 1.32.0, mise: "aqua:zizmorcore/zizmor"}   # or "pipx:zizmor"
  actionlint: {version: 1.7.12, mise: "aqua:rhysd/actionlint"}
```
Then:
- `seikika tools --mise` prints the merged `mise.toml` for the included packages;
- `seikika doctor` reports missing or wrong versions;
- the rules that need a missing tool stay `unknown`, which is D70's honest-missing-data rule.

Whether zizmor has an aqua entry is unverified; zizmor's own docs list Homebrew, PyPI, cargo,
conda-forge and a GHCR image.

## 4. The SDLCs in Seikika for Seikika

`.seikika/sdlc/layers.yaml` and `.seikika/sdlc/stages/<layer>.yaml` declare each stage. A stage has:
- intent and exit criterion;
- the commands that carry it out;
- the checks (CI, scripts, tests) that verify it;
- its docs;
- its status (`built`, `partial`, `designed`, `missing`);
- its open gaps.

The workspace connector's new generic **`data`** source reads them. It adds a content hash, for
assessments, and `missingPaths` for docs and checks that don't exist.

| Scorecard | Kind | Rules |
|---|---|---|
| `sdlc-stage` | SdlcStage | bronze: a checkable exit criterion, documented (paths exist); silver: agent-operable (has a command), automated (has a check); gold: built, no open gaps |
| `sdlc-layer` | SdlcLayer | bronze: every stage the layer needs is declared; silver: no stage missing; gold: every stage built |
| `review-sdlc-stage` (advisory) | SdlcStage | Assessments against the `sdlc-stage-quality` rubric: executable exit, an agent can complete it, reuses released artifacts, decoupled from core |

The `reuses-artifacts` and `decoupled-from-core` criteria are the two failures you named, written as
questions an agent answers per stage.

## 5. Revised recommendation for packages

The recommendation in [packages.md](./packages.md) §4 (git-first identity, OCI mirror on the same
digest, data packages with typed parameters) stands. A package now has three parts:

| Part | Format | Pinned in |
|---|---|---|
| Standards | fragments, fixtures, tests, rubrics, skills (data) | `seikika.lock` ([package identity](../reference/package-identity.md)) |
| Connectors | builtin, executable (per-platform assets) or WASM component | `seikika.lock` (one digest per platform or component) |
| Tools | declared versions and mise/aqua identifiers | `mise.lock` (the consumer's) |

**Implementation status (D90):**
- **Step 1, released as v0.1.0:** `dist` config and `release.yml` (actions pinned by SHA), the image workflow, and `actions/report` `seikika-version`. This repository's CI may still build from source for dogfood; external consumers pin the release. Tools in CI download by checksum (`scripts/ci-tools.sh`).
- **Steps 2–3, built:**
  - `package: github:owner/repo[/app]@version`;
  - `seikika install` (pins per-platform SHA-256 in `seikika.lock`, refuses mismatches, `--frozen` for CI);
  - `tools:` and `seikika doctor` (`--mise`);
  - covered end to end by `crates/seikika-cli/tests/install.rs`.

- **Step 4, built:**
  - `include: [{package, with}]` with typed parameters that may only tighten;
  - git packages cloned and pinned in `seikika.lock` by the digest of [package identity](../reference/package-identity.md), verified on every load;
  - the first package, `packages/github-actions/` (D70's standards, with connectors and tools), extracted from S4S with an identical ratchet;
  - the package tests itself in `packages/github-actions/tests`;
  - the second package, `packages/pnpm-expo/` (pnpm workspace + Expo app scorecards on new workspace facts, D01M7Y6X38AERPBT0YH1AG5TBRD);
  - the third package, `packages/storybook/` (Storybook catalog scorecard on `storybook` workspace facts, D01M7YNZFP68W0DR24PEA6T3FVM).
- **Step 1, release distribution:** cargo-dist publishes archives and shell and PowerShell
  installers. Starting with the branded v0.2.0 release, operators can use mise's GitHub backend and
  pin each app to the same version. CI consumers can set `seikika-version` on `actions/report`.
  See the [mise adoption decision](../decisions/D01M8BJDPAP97XH4AQSQCN1C0X2.md) and the
  [release guide](../RELEASING.md#install-what-a-consumer-needs).
- **OCI mirror, built (2026-12-08, [D01M9A9DSE75H37K5HM2RZZVMW4](../decisions/D01M9A9DSE75H37K5HM2RZZVMW4.md)):** a package is also `oci://HOST/REPO:TAG` or `@sha256:…`, and `SEIKIKA_PACKAGE_MIRROR=oci://HOST[/PREFIX]` serves the same digest as git ([packages.md](./packages.md) §4.5).
- **Not built:** WASM connectors (step 5), deterministic archives, Homebrew, npm and aqua registry entries.

**Build order**, because each step unblocks the next stage in the catalogue:
1. maintainer/release (`dist`, image, attestations);
2. executable connectors resolved from `seikika.lock`, plus a published Rust SDK and scaffold;
3. `tools:` and `seikika doctor`;
4. the package format and `include: package:`;
5. WASM components.

## 6. Authoring a second package (checklist)

There is no `seikika package new`. Copy `packages/github-actions/` (CI), `packages/pnpm-expo/`
(JS/Expo workspace) or `packages/storybook/` (Storybook catalog) and trim. Worked examples live
there; this checklist is the short path aimed at a *second* package author who has already read
[packages.md](./packages.md) §3.

### 6.1 Layout

| Path | Role |
|---|---|
| `seikika-package.yaml` | Name, package `version:`, typed `parameters`, fragment globs |
| `fragments/*.yaml` | Kinds, scorecards, maps (manifest schema) |
| `tests/fixtures/*.ndjson` | Connector-shaped records that exercise every exported rule **both ways** (meta / D71) |
| `tests/seikika.yaml` + `tests/*.test.yaml` | Mini-portal that includes the package and asserts levels |
| `README.md` | Consumer diff: exact `include`, connector config delta, **minimum Seikika binary** |

### 6.2 When a package needs new facts

| Need | SDLC layer | What to do |
|---|---|---|
| New record kinds / fields from files in the checkout (e.g. `js-workspace`, `expo-app`) | **package author SDLC** | Supply an independent NDJSON tool, declare its record kinds in a runner job and test the package with the emitted facts |
| New scorecards / CEL over **existing** record shapes | **package author SDLC** | Fragments + fixtures + `seikika test` only |
| Remote / executable connector | **package author SDLC** (after executable connectors land) | Outside the in-image path; see §3.2 |

**Sequencing trap:** high-value Expo/pnpm rules needed workspace facts first. A YAML-only author
cannot invent `js-workspace` fields; empty scorecards on an old binary look like a broken include.
Document the minimum Seikika release that emits the required records in the package README.

Do **not** naively reuse S4S's `maintainer-package` / `PackageJson` for a pnpm monorepo or Expo
app — see [package-standards.md](./package-standards.md) §6. Prefer `packages/pnpm-expo` (or new
facts + scorecards) instead.

### 6.3 Meta bronze, fixtures, and `seikika test`

1. Every exported rule must pass on one fixture entity and fail on another (D71).
2. Run `seikika test packages/<name>/tests` until green.
3. Package tests are **fixture NDJSON**, not a live connector run. Keep field shapes honest against
   the connector that emits them (or drift will only show up in a consumer report). An optional
   in-image connector-over-tree package-test mode is deferred.
4. Before calling the package publishable, every exported rule/scorecard must reach **meta bronze**
   when scored in a portal that includes the package (tested, explained, both outcomes).
5. The including portal is credited with the package's test portal
   ([D01M99N8QYMHMHDV1N7H97AV9EZ](../decisions/D01M99N8QYMHMHDV1N7H97AV9EZ.md)). When it is
   described, each included package's `tests/seikika.yaml` is loaded, its tests run, and their
   pins and fixture outcomes count for every rule, scorecard, kind and field whose content matches
   what that portal tested. Scorecards compare their scope (kind and `appliesTo`), levels and rule
   hashes, since owner and track are parameters that don't change what a card rates. A parameter that changes a rule's check changes its hash, and that rule's credit
   lapses until the operator tests it. `seikika vendor` copies `tests/` with the package for this.

Use `seikika validate packages/<name>/tests` as the authoring gate. Loading the test portal
validates the package it includes. On 2026-11-28, three warm local runs with the prebuilt
CLI from commit `0f28bbf3` validated the GitHub Actions package test portal in 0.059–0.063 s.
Its fixture tests ran in 0.114–0.128 s and the pattern-count fixture tests in 0.045–0.052 s.
The compatibility gate still requires testing each supported release and platform. See the
[measurement record](../audits/evidence/assessment-improvement-2026-11-28/batch-06/stage-timings.csv).

### 6.3.1 What the meta-scoring rules ask of a new package

Seikika for Seikika scores a package's definitions as soon as `.seikika` includes it, and the
ratchet fails each regression. The evidence comes from the package's own test portal (§6.3 step 5),
so pin outcomes in `packages/<name>/tests`, not in `.seikika/tests`. PR #408 met the rules below one report at a time (friction #427).
Meet them before the first report. `.seikika/STANDARD.md` lists every `meta-*` rule with its fix,
and `seikika report .seikika -o failures` shows which ones the package fails now.

| Rule | What it asks |
|---|---|
| `meta-rule` `tested`, `pins-both-outcomes` | Each rule has a test expectation that it passes for one fixture entity (`== 'pass'`) and one that it fails for another (`== 'fail'`, or its evidence compared) |
| `meta-scorecard` `every-rule-tested`, `fixtures-reach-every-level` | Fixture entities reach every level of each scorecard, and every rule is in a test |
| `meta-scorecard` `concise-title` | A scorecard title of 32 characters or fewer; detail goes in `description:` |
| `meta-kind` `in-fixtures`, `tested` | Each kind has fixture records and one test expectation that reads a fixture entity |
| `meta-rubric` `in-use`, `guided` | Each rubric is used by one assessment, and each criterion's `guidance:` says what counts as fail |
| `maintainer-task-runner` `ci-calls-tasks` | A CI step for the package calls a mise task, not a command written out in the workflow |

Write evidence that doesn't grow with the codebase (friction #425). The ratchet counts evidence
entries, so a rule that lists one entry per failing file turns every new file into a regression,
although nothing got worse. List one entry per kind of file and outcome, such as
`*.yaml (such as actions/report/action.yml)` ([D01M966B03WA8JCCJAVN84VF4HD](../decisions/D01M966B03WA8JCCJAVN84VF4HD.md), point 8).

### 6.4 CEL next to scorecard examples

`seikika validate` rejects undeclared CEL functions (they otherwise fail at evaluation as
`cel.function`). Practical rules for package authors:

| Do | Don't |
|---|---|
| Build list evidence with `.map(v, '…' + v)` (see `pnpm-expo` `toolchain-aligned`) | Call `join()` — it is not provided |
| Use `${param:name}` for typed parameters, including **booleans** | Assume parameters are only integers with `tighten:` (that is what `github-actions` shows; `requireHoisted` in `pnpm-expo` is the boolean example) |

```yaml
# boolean package param (packages/pnpm-expo)
parameters:
  requireHoisted: {type: boolean, default: false, …}
# in a rule:
check: "!(${param:requireHoisted} || entity.hasExpoApps) || (entity.linkerDeclared && …)"

# list evidence without join:
evidence: "entity.ciNodeVersions.map(v, 'ci node-version=' + v)"
```

### 6.5 Consumer README, pins, and release handoff

Before operators adopt:

1. **README consumer diff** — exact `include:` line, `builtin:workspace` (or other) config delta,
   and “requires Seikika ≥ *x* with facts *y*”.
2. **Consumer pin = git tag that contains the package directory.** `seikika install` clones
   `--branch v<version>` after stripping a leading `v`. A package `seikika-package.yaml`
   `version: 0.1.0` can lag the Seikika release tag that first *contains* the package (e.g.
   consumers pin `@0.1.1` / tag `v0.1.1` while YAML still says `0.1.0`). **Pins follow the git
   tag**, not only the YAML `version:` field.
3. **Minimum Seikika binary** for any new connector facts (separate from the package tag when
   needed): e.g. `js-workspace` / `expo-app` need Seikika ≥ `0.1.1`.
4. **Release-handoff-before-adopt:** cut (or wait for) a release/handoff note that names the safe
   package tag, `actions/report` ref, and `seikika-version` together, then flip consumer CI. Do not
   start fleet adopt on a commit SHA pin alone — install resolves tags, and report CI expects a
   populated package cache for that tag.
5. **In-repo consumers on a released binary.** A workflow here that runs a pinned `seikika-version`
   rather than the checkout's build (the release retrospective audit) has its portal and package
   tests validated with that release on every pull request (`pinned-release` in `ci.yml`). A
   package change the pinned release rejects fails the pull request instead of turning the
   scheduled job red on `main`; bump the pin in the same change.

Worked consumer text: [`packages/pnpm-expo/README.md`](../../packages/pnpm-expo/README.md).

## Sources

Read on 2026-11-20 through web search summaries; secondary sources are marked.

- `dist` (formerly cargo-dist): README https://raw.githubusercontent.com/axodotdev/cargo-dist/main/README.md ;
  GitHub attestations https://axodotdev.github.io/cargo-dist/book/supplychain-security/attestations/github.html ;
  changelog https://axodotdev.github.io/cargo-dist/changelog
- aqua: cosign and SLSA verification https://aquaproj.github.io/docs/reference/security/cosign-slsa
- mise: backends https://mise.jdx.dev/dev-tools/backend_architecture.html , aqua backend https://mise.jdx.dev/dev-tools/backends/aqua.html , registry https://mise.jdx.dev/registry.html
- npm platform packages (secondary): https://blog.sentry.io/publishing-binaries-on-npm/ ; npm RFC https://github.com/npm/rfcs/issues/438 ; lockfile issue https://github.com/npm/cli/issues/4828
- WASI 0.2 https://bytecodealliance.org/articles/WASI-0.2 ; Extism and the component model https://github.com/extism/extism/issues/666 ; Wasmtime plugins and OCI (Plumber's Summit) https://bytecodealliance.org/articles/plumbers-day-1
- zizmor installation https://docs.zizmor.sh/installation/ ; actionlint installation https://github.com/rhysd/actionlint/blob/main/docs/install.md
- This repo: [packages.md](./packages.md), [connector-control.md](./connector-control.md),
  [sdlc.md](../sdlc.md), [maintainer-sdlc.md](./maintainer-sdlc.md),
  [seikika-for-seikika.md](./seikika-for-seikika.md), [decisions.md](../decisions/README.md) D40, D45, D63,
  D70, D87, Q12, Q15.

### Verify a first-party package in the working tree

From the repository root after the normal workspace install and CLI build, run
`pnpm --silent verify:package capability-coverage` (replace the slug).
The JSON result names the first failed stage, downstream stages left unrun, and remaining CI gates.
The command validates the fixture portal, runs its expectations, builds the site in a new
directory and follows the selected package's directory card, overview, reference, worked
example and screenshot in Chromium. Use `PLAYWRIGHT_CHROMIUM_EXECUTABLE` for a system browser
or install Playwright Chromium. A fixture that expects a rule to report a finding should pass.

A portal can advertise a local recipe in `policies.consumerChecks`. Each entry declares
a name, checkout-relative path regexes with a named `subject` capture, command arguments
and expected artifacts. An optional `except` list omits exact checkout paths. Preflight substitutes `{subject}` and returns both lists for the
first matching pattern of each recipe, including for proposed paths. The command is an
argument array for the reviewer to inspect. Preflight itself does not execute it.
