# AGENTS.md: Working on Seikika

Seikika helps people and agents make good software by engineering the standards they rely on.
Use the [project charter](npm/site/src/content/docs/philosophy/index.md) to guide decisions about
what matters, what the evidence establishes, and how a team can improve from its actual baseline.
At first adoption, audit the team's existing software, checks, and review practice before choosing tools or targets.

**Start with Rust and stay with it where practical.** This includes new maintainer tools,
repository checks, tests, benchmarks and automation. Keep shell glue simple. Use existing
Python tools as documented, but avoid adding Python scripts or inline Python for new logic.
Keep ecosystem-specific code and independent reference implementations where they serve
that purpose. Leave unrelated working code alone.

- **Avoid new crates.** Extend the closest existing module or add a module, subcommand or
  binary target in the same package. Create a crate only when you need an
  [independent compilation, dependency or distribution boundary](docs/decisions/D01MA792GR2F8M6AVHR8VWVGR9D.md).
- **Avoid new dependencies.** Check the standard library, project code and existing
  dependencies first. Reuse workspace versions and enable only the features you need.
  Add a dependency only when its capability, correctness or maintenance benefit justifies
  the extra build and upkeep costs.
- In the change summary, explain why you chose another language for new logic or why you
  needed a new crate or direct dependency. For dependencies, summarize what they pull in.

Our Phase 1 goal is to turn professional judgment into executable knowledge. When a review
uncovers a failure, save the smallest example that exposes it and a healthy control. Reuse
an existing tool or add a check for the part those examples let you decide. Keep the remaining
question in the rubric with its evidence and limits. Reopen it when a real case escapes.

Apply standards to standards. When setting up a portal, start with
[meta-scoring](packages/meta-scoring/README.md) or explain the equivalent review you chose.
Try the advice in a fresh consumer. Show which evidence came from the package and which
judgments depend on local use. Never treat an absent assessment as approval.

When authoring a standard, state the obligation, scope, rationale, owner, and evidence that would
show conformance. Prefer a reproducible check where it can decide the question. Use a rubric with
observable criteria when judgment is required. Give people and agents a supported path to comply,
then gate only what the operator has chosen to enforce. Keep prose, fixtures, check and repair
guidance linked at the source so the portal, report, and agent guidance can point to the same
requirement. [Write standards as executable documentation](npm/site/src/content/docs/philosophy/index.md#write-standards-as-executable-documentation)

For every metadata change, [keep facts with their source](standards/README.md#where-metadata-belongs).
Run `python3 -B verification/guide show metadata-placement` even when path lookup misses it.
Derive what you can, reuse the file’s conventions, then consider a small embedded extension.
Before adding a sidecar, explain the constraint and demonstrate how readers detect drift.

Start every broad review with a [citable inventory and a shallow pass](standards/README.md#inventory-before-deep-review).
Compare all in-scope items on the same signals, including unknowns. Explain why the
selected items come first before investigating them in depth. Run `python3 -B verification/guide show broad-review`.

Before editing, consult the [standards handbook](standards/README.md) and run
`python3 -B verification/guide find PATH --brief` for each affected checkout-relative path.
Use `python3 -B verification/guide show SLUG` to read the matched examples, evidence limits
and reopen conditions. Check the current portal for enforcement. A foundation trial label
records the original proposal. No match leaves scope
undecided. For a new or changed standard, exercise its companion on a fresh reader and
record disputed interpretations. Apply this to the handbook and its own checks too.
Preserve failures and handoffs so the next session can challenge the decision.

The Rust core, CLI, catalog, and portal put that purpose into practice. Keep ecosystem tools useful
on their own ([Seikika and tools](./docs/design/seikika-and-tools.md)). **Status:** v1 is being implemented
milestone by milestone from [docs/v1-spec.md](./docs/v1-spec.md); M0–M4 are done (see *Building*
below). **Focus (D01M80Y0XEK069GD08VCCNF0WB8):** prove value from both ends. Some sessions work bottom-up, at a single
repository ([docs/design/repo-value.md](./docs/design/repo-value.md)); others work top-down, on the
central portal, inspired by Backstage, DX and Port. Federation is unpaused, and how the two ends meet
is decided once both are proven. Say which end you work on. Self-service actions (M5) are built,
federated (D01M86BY3YQX3SA1W99QXF1QA1H, [federated-actions.md](./docs/design/federated-actions.md)). The design documents remain the source of intent, and an agent plugin skeleton lives in
`plugins/`.

**Four SDLC layers ([docs/sdlc.md](./docs/sdlc.md), D63, D87).** Say which one you mean:
1. **Maintainer SDLC**: build Seikika and verify its standards against real consumer behavior
   ([maintainer-sdlc.md](./docs/design/maintainer-sdlc.md)). The working rules below are its rules.
2. **Package author SDLC**: prove and version standards and connectors that other teams can reuse
   ([package-author-sdlc.md](./docs/design/package-author-sdlc.md), second-package checklist §6).
   It forks from the maintainer SDLC at *test*: test against released Seikika versions, then
   distribute.
3. **Operator SDLC**: choose standards and gates that fit the teams using a *portal*
   ([sdlc.md](./docs/design/sdlc.md)).
4. **User SDLC**: build *apps* using portal evidence and actions, and show owners where a rule fails in practice
   ([user-sdlc.md](./docs/design/user-sdlc.md)).

**DX Benchmarks ([docs/design/dx-benchmarks.md](./docs/design/dx-benchmarks.md), D01M82X2K0DYWTCA23MQJ4CKR0Z)
are how we find Seikika's rough edges and prove its claims.** In each, fresh coding agents do real
lifecycle work on open-source forks, once with Seikika and once with its strongest alternative. The
bar is set before the run and the losses are published. Each benchmark measures one or more of the
four SDLC layers. A claim that Seikika makes something easier for agents needs one. They are
catalogued in `.seikika/benchmarks/` and scored by `maintainer-benchmark`. Close known friction
before running one.

## Read first

1. [README.md](./README.md): the document map.
2. [docs/decisions/](./docs/decisions/README.md): one file per decision. Open questions are
   [docs/questions.md](./docs/questions.md). **This is the source of truth for what's decided.**
3. [docs/plan.md](./docs/plan.md): architecture and roadmap. §4.7 indexes the detailed designs.
4. [docs/glossary.md](./docs/glossary.md): shared vocabulary.
5. [docs/research-log/](./docs/research-log/README.md): how research was done, blocked hosts, and what was
   verified hands-on, one file per entry (D01M94B8SPAKTTEG6RPF0DBZXRV).

**Implementing?** Build from [docs/v1-spec.md](./docs/v1-spec.md) (milestones M0–M6, contracts, API,
MCP, CLI, data model, properties) and test against
[examples/reference-portal](./examples/reference-portal/README.md): your pipeline must reproduce its
`expected/` outputs byte for byte, and its acceptance scenarios define "done".

**Everyday local work.** Start with `mise run focus` from the checkout root. It reads the
committed policy, includes staged, unstaged and untracked paths, and writes a review plan to
`target/focus/`. Run the affected native tests and keep the failing example. Use the
[review guide](docs/design/pr-assessments.md) for fallback checks and evidence.
Leave routine assignments to the team tracker. Record a cited decision when judgment is needed.

**Portal work.** Run `mise run seikika:check` to validate the portal and run fixture
tests. It installs the pinned release under `target/local` on first use. Without mise, run
`python3 scripts/local.py setup` once per checkout, then use
`python3 scripts/local.py` to validate the portal and run its fixture tests. Pass CLI arguments such as
`python3 scripts/local.py validate .seikika`.
See [local reports and assessments](.seikika/README.md#run-it) for prerequisites and commands
to read scores, the review queue, findings and briefs. The first run needs authenticated
GitHub CLI access to Actions artifacts. These commands read Cargo metadata without compiling
Rust. They skip expensive checks such as coverage and SDK docs.

For unreleased changes, run `SEIKIKA_SOURCE=1 mise run seikika:check` or build and use
`python3 scripts/local.py --source quick` or pass CLI arguments after `--source`.
Rebuild after source changes. Keep CI, generated files, baseline updates and full verification on
the checkout build. Use `scripts/self-portal.sh serve` for the full internal portal.

For each release, compare the starter on the same machine with
`python3 scripts/local_perf.py --baseline PREVIOUS_BIN_DIR CANDIDATE_BIN_DIR`.
Supply directories with the CLI and matching connectors. Save stdout as JSON and investigate
flagged medians before changing `vars.seikika_release` and `vars.seikika_commit` in `mise.toml`. See the
[starter measurement plan](benchmark/proposals.json) for the scope and thresholds.

**Building:** run `mise trust` and `mise install` for the development toolchain (see
[local prerequisites](./docs/design/maintainer-sdlc.md#5-local-prerequisites)). The checks are mise
tasks with the names CI calls ([task-runners.md](./docs/design/task-runners.md), D01M94XJB5Q7H95Y1S8HVWW5G2P):
`mise tasks ls --all` includes OpenClauseSpec and verification tasks. On a fresh checkout, run `pnpm install --frozen-lockfile` and `mise run build`
to generate the Rust-embedded UI and offline report and build `target/debug`; rebuild after frontend edits.
`mise run check` runs the fast checks: the task definitions, Yamark formatting (yamark 0.6.1, D97, pinned
in `scripts/requirements-yamark.txt`) of every tracked `.yaml` and `.yml` except the generated
`pnpm-lock.yaml` and `.github/workflows/release.yml`, which `dist plan` owns (D98), the ULID encoding
of decision ids (D01M7XKEXQH4HG5371629M50E2G), one research-log file per entry
(D01M94B8SPAKTTEG6RPF0DBZXRV), the Rust and npm module boundaries
([module-coupling.md](./docs/design/module-coupling.md)), ESLint on the npm workspace, `cargo fmt` and the tool pins: every
version pinned outside `mise.toml` must match its `[tools]` (`scripts/check-pins.py`). Then run `mise run test:rust`,
`mise run lint:rust`, `mise run check:parity` (`seikika validate` against
`examples/reference-portal/tools/validate.py`) and `target/debug/seikika validate examples/reference-portal`.
`.github/workflows/ci.yml` runs all of this. **M0–M4 are done.** Commands: `validate`, `test`,
`plan --local --base <manifest>`, `derive`, `serve [--database-url]`, `push`, `token create`, the reads
(`get`, `query`, `search`, `graph`, `owner`, `explain`, `score`, `scorecard`, `refresh`, `actions`), `mcp` (stdio
bridge), `connector test`, `describe`, `report` (repo portals and the ratchet, D66) and `run` (self-service actions, federated). The server also hosts `/mcp` and the UI at `/`, and supervises the
`seikika-connector-{github,git-files}` binaries; `seikika-connector-scim` runs remotely. The
acceptance scripts `scripts/m2…m4-acceptance.sh` need Postgres 16; M3 and M4 also need
`SEIKIKA_OPENFGA_BIN`, and M4 needs Node with Playwright. **M5 (actions) is built with federation (D01M86BY3YQX3SA1W99QXF1QA1H)**: the `run` command lists, previews, runs and verifies actions in a checkout, through a parent portal or against a served one (`--url`), and `scripts/m5-acceptance.sh` (no network, no Postgres) is its exit check; the integration test of the `github` connector's actions in a GitHub organization remains. Meanwhile [`portal/`](.seikika/README.md) is Seikika for Seikika: `seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json` (with zizmor 1.32.0, actionlint 1.7.12 and ruff 0.14.0 installed; `seikika doctor .seikika` checks) scores this repo against the three SDLC layers' standards (D65), including the agent skills in `plugins/` (`maintainer-skill`, D72) and [task-based operator guidance](docs/design/cli-skills.md) and the first-party connectors (`maintainer-connector`, D73) and direct Cargo dependencies (`maintainer-dependency`, D74) and agent instruction files (`maintainer-agent-doc`, D75) and npm manifests (`maintainer-package`, D76) and the JSON Schemas it compiles (`maintainer-schema`, D77) and the example write-ups agents copy (`maintainer-example`, D78) and the agent plugin packages it ships (`maintainer-plugin`, D81) and harness aliases plus the check commands named in `AGENTS.md` (`maintainer-agent-doc`, D82, D83) and cited decision ids (`maintainer-docs`, D84) and GitHub Advanced Security config (`maintainer-supply-chain`, D85) and the repository level, which is the lowest of those scorecards (`maintainer-repo`, D86) and the public docs pages (`maintainer-site`, D91) and the Python it maintains, through ruff in the SARIF slot (`maintainer-python`) and the HTML report the site publishes (`seikika report`, D92; host slots, D93), and CI fails on regressions (D66); if you improve something, rerun with `--update` and commit `.seikika/results.json`. After the adoption audit, pilot repos can run the selected checks with the `actions/report` GitHub Action and `examples/repo-portal-starter` (D69). Scorecards are scored too (`meta-rule`, `meta-scorecard`, D71): a new rule must be tested, explained and decided on fixtures from its first commit. Judgement is pushed, not pulled: brief yourself with `seikika assess brief`, write the assessment to `.seikika/assessments/`, and run `seikika assess check .seikika` (D79, D80; [review procedure](plugins/seikika-operator/skills/seikika/references/review.md)). Every layer's stages are catalogued in `.seikika/sdlc/` and scored (`sdlc-stage`, `sdlc-layer`, D87). Federation's actions up and runs down are built (D01M86BY3YQX3SA1W99QXF1QA1H); the rest is design (D68); packages are git-first with an OCI mirror (D89; `packages/` holds ours, included by S4S and tested in their own `tests/` portals), and Seikika, connectors and tools are distributed per D90.

Before pushing changes to top-level `scripts/*.mjs` or `scripts/*.mts`, run `mise run check:adoption`.
This checks ESLint across those modules, the strict TypeScript cohort in
`scripts/tsconfig.checks.json` and workspace Clippy on all targets. Install locked dependencies,
build the CLI and runner and cache Cargo dependencies first. Fix diagnostics and rerun.
Preserve checked files and add the next module when ready. Review new enrollment before updating
the baseline. For Rust warnings run `mise run lint:rust` and repair the affected target.
Check the advisory findings in the same output. When checks or instructions change, follow the
[assessment procedure](.seikika/adequacy/README.md).

Shell script checks use [the shell standards package](./packages/shell/README.md). Run
`mise run check:shell` and `mise run test:shell` for the isolated regression suite.

Before editing, identify the standards that govern the change, including applicable rules, tracks, campaign targets, assessment criteria and CI checks. For routine edits where those assignments are known, you may establish scope from the current policy and authoritative checks. One discovery step can cover several files with the same assignments. In the handoff, name the scope and policy used, the checks actually run, their results and any missing or uncertain evidence.

Use `seikika skills preflight PATH --portal .seikika` from the checkout root when a new path, overlapping standards or a policy change makes scope uncertain. For changes to standards themselves, start with the owning YAML fragment and inspect the assignments for each affected definition. Resolve pending assignments after saving or changing policy. Run the applicable checks on the saved change whichever discovery method you use. [File-size examples](experiments/file-size-authoring/README.md) · [Meta-scoring walkthrough](npm/site/src/content/docs/packages/meta-scoring.md) · [Steward hearing](https://github.com/seikika/seikika/issues/211)

When a connector fails during file preflight, fix its prerequisite or use the printed `--skip` option to inspect partial evidence. Verify any assignments that depend on the skipped connector separately.

Before designing or revising a benchmark, use the [benchmark authoring skill](.agents/skills/author-benchmark/SKILL.md) to register the task, challenge its grader and request an independent claim-fit review.

For prose edits, use the [writing profiles](docs/design/writing.md). Run
`mise run check:writing PATH` on the saved draft from the checkout root. Fix errors and
new warnings. Check suggestions against the evidence. Preserve commands, citations and
historical records. For a rule change add failing and passing cases, run
`mise run test:writing` and inspect the full `maintainer-writing` ratchet before updating
the baseline. A clean lint result leaves example verification and reader review open.

For public documentation edits under `npm/site/src/content/docs/`, read the [compiled writing skill](.agents/skills/write-seikika-docs/SKILL.md) before drafting. Run its page check on the saved draft and record example evidence in the PR or research log.

For first-party standard packages, run `pnpm --silent verify:package SLUG` to check fixtures and follow the published guide from a fresh build.

When introducing a language or file format into maintained code, review the tools and evidence for its scope and record the decision in `.seikika/coverage.json`. Run `seikika tools coverage --changed-since BASE --fail-on-new-type` with the PR merge base. [Maintainer tooling standard](docs/design/maintainer-sdlc.md#tooling-for-each-maintained-language-and-file-format)

When maintaining Seikika's npm manifests, use the [package skill](.agents/skills/edit-seikika-package/SKILL.md). For contracts in `crates/seikika-model/schema/`, use the [JSON Schema skill](.agents/skills/edit-seikika-schema/SKILL.md). Record the result from the relevant consumer as well as the scorecard.

## Operator plugin

Use `seikika --help`, subcommand help and [operator documentation](https://seikika.com/operators/standards/).
For task guidance, open the optional [operator skill](plugins/seikika-operator/skills/seikika/SKILL.md).
Use its build guide for new standards and its review guide for uncertain outcomes.
Keep command syntax in the CLI. Add a procedure only for a demonstrated task gap.
See [the routing decision](docs/design/cli-skills.md).

`npm/site/.generated/report.json` is generated by the pages workflow and is not committed; preview it with
`scripts/regen-site-report.sh`. CI, Pages and the Cloudflare preview set up the pinned tools through one
entrypoint, `mise run report:self -- ARGS` (`scripts/self-report.sh`): it runs `seikika doctor`, then
`seikika report .seikika ARGS`, or stops after the setup with `--setup-only`, as CI does before the ratchet. The ratchet verdict is the gate (D01M7Y5VWKW5TDS0VQWZFPRQ27N).
To get the pins into a local shell after building the CLI and connectors, run
`setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"`. This entrypoint also
installs mise and PyYAML when starting from a cloud session without them.

## Repository layout

```
docs/plan.md                 architecture + roadmap (no time estimates; phases end in exit criteria)
docs/decisions/             one file per decision; the filename is a ULID (D01M7XKEXQH4HG5371629M50E2G)
docs/questions.md            open questions (Q numbers)
docs/research.md             landscape and validation
docs/authorization.md        ReBAC / OpenFGA design
docs/ocean.md                Port Ocean review
docs/red-team.md             competitor-perspective gap review (with status)
docs/principal-review.md     principal-engineer review (with resolutions)
docs/adversarial-critique.md whether to build at all: hypotheses, alternatives, kill criteria
docs/technology-critique.md  sprawl and replaceability review; proposed minimal architecture
docs/sdlc.md                 the four SDLC layers: maintainer, package author, operator, user (D63, D87)
.seikika/                    Seikika for Seikika: this repo's own portal and standards (D65); .seikika/benchmarks/ catalogs the DX Benchmarks
docs/design/*.md             one detailed design per capability (maintainer-, user-sdlc.md and sdlc.md = operator)
docs/examples/*.md           worked examples (e.g. approved GitHub Apps)
docs/glossary.md
docs/research-log/            one file per hands-on check, YYYY-MM-DD-slug.md (D01M94B8SPAKTTEG6RPF0DBZXRV)
docs/v1-spec.md              the implementation contract for v1
Cargo.toml, crates/          Rust workspace (v1-spec §4); `seikika-cli` builds the `seikika` binary
yamark.toml                  YAML formatting (Yamark 0.6.1, D97)
crates/seikika-model/schema/ JSON Schemas compiled into the binary (manifest, protocols, assessments)
scripts/                     repo checks and acceptance scripts (m2–m4-acceptance.sh)
npm/ui/                      the minimal UI (Astro + Vue; dist/ is embedded in the binary)
npm/                         pnpm workspace for the embedded UI, Vue kit, report integration and site
examples/reference-portal/   reference implementation anchor: manifest, schemas, fixtures, oracle, authz tests
experiments/                 reproducible experiments and the DX Benchmarks' harnesses (dx-benchmarks.md)
plugins/seikika-operator/    optional operator skill and MCP bridge
actions/report/              GitHub Action: `seikika report` with a ratchet, for pilot repos (D69)
```

## Working rules (maintainer SDLC)

The full loop, check pyramid and measured timings are in
[docs/design/maintainer-sdlc.md](./docs/design/maintainer-sdlc.md).


- **Branching** (D01M8BGV74Y3HZ8FGVER94F2JXG). Start from current `main`, open a focused PR, and wait for the applicable
  checks before merging. Keep commits scoped. Merge through the queue, which tests the change on the
  newest main (D01MAZK36GAHJ0DWJ3SCNVX4NP3), so update the branch only when it conflicts.
- **Third-party permissions** (D01M9DTZ6P8F44KYTRDCZH15QMB). Before using or integrating a tool,
  confirm and record that the intended use complies with applicable terms, licenses, and agreements.
  Pause unresolved uses and reject uses that would violate those obligations. Recheck material
  changes. [Tool review procedure](docs/design/seikika-and-tools.md#review-third-party-permissions)
- **Before each push**, run CI's own jobs here: `python3 scripts/ci-local.py start`, then `wait` until
  it ends, and `start --failed` after a committed fix. It reads ci.yml, tests HEAD merged into the
  base (`--base REF`) in a checkout of its own, and names the first error of each failed step. Run
  one command with CI's pinned tools as `python3 scripts/ci-local.py exec -- mise run check`, or source what
  `python3 scripts/ci-local.py env` prints. Keep no
  private list of checks. Fix the script when it falls short.
- **Before each commit**, stage the intended hunks and run Open Code Review on the staged candidate.
  Inspect the findings, review again after restaging, and record the matching Git trailer.
  Follow the [local commit review workflow](packages/local-code-review/README.md).
- **DX Benchmarks:** follow [dx-benchmarks.md](./docs/design/dx-benchmarks.md) §4:
  - pre-register the bar before the run, and pick the strongest rival arm;
  - run on open-source forks at pinned commits;
  - publish the result as written;
  - triage the friction into fixes;
  - add or update the entry in `.seikika/benchmarks/`. Archive it, with `servedValue`, once it has
    served its value.
- **Generated files:** before pushing, run `scripts/check-generated.sh`. It checks what CI regenerates and diffs
  (`STANDARD.md`, the maintained-Python roster, compiled skills, the site's CLI reference, Rust and YAML
  formatting, the ratchet baseline); `--write` regenerates the stale ones. Never hand-merge `.seikika/results.json`. On a conflict, take upstream's copy
  and rerun `--update` ([.seikika/README.md](.seikika/README.md#layout), D95); `scripts/sync-main.sh` merges
  `main` that way, regenerates, and leaves the merge staged for review. After OpenSSF greening
  (or any change that improves `maintainer-openssf`), commit the same baseline CI uses:
  `seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json --update`
  (refresh OpenSSF scores first **with** the runner / Scorecard, then rewrite under `--skip` so crate
  facts are not left `unknown`). The site's copy of the report is generated by the pages workflow,
  not committed (D01M7YAXH89ZJQ7Q4HP77NMHBX8); preview it with `scripts/regen-site-report.sh`
  (installs the same zizmor 1.32.0, actionlint 1.7.12 and ruff 0.14.0 pins as pages CI) — a bare
  `report … -o web` without those tools writes `unknown` for ci-lint rules. New S4S standards go in
  `.seikika/standards/<topic>.yaml`.
- **Friction** (D01M96BRJD6A4VTSAFRW5QRPRPT). When something in the loop costs you time, report it
  before you finish. That covers a failing helper, a misleading message, a tool you cannot install, or a
  workaround you had to invent. Write what happened, the evidence and the smallest improvement to a
  file, then run `python3 scripts/friction.py report --key AREA/slug --layer LAYER --title "…" --body-file FILE`.
  It adds your evidence to the issue that already has the key instead of opening a duplicate
  ([friction-reports.md](./docs/design/friction-reports.md)). A review's finding that no check
  catches goes in a `health` issue the same way: add `--kind health` to `report`
  (D01M974GY521ZQJ5WYY5BY2P3E1, §6).
  A workaround you use twice, such as a private script or a repeated `export` line, is friction even
  if it works. A daily [retrospective](./docs/design/maintainer-retrospectives.md) looks for these and
  fixes the costliest (D01MASA671JDC82786A8VK650PK).
- **Stale assessments:** leave them stale in a feature change unless it falsifies a verdict (a cited
  file removed or renamed, or the described behavior changed). PR CI reports staleness without
  failing, and release preflight re-assesses stale entities in one batch
  (D01M8VWHQNYQF2KWY07D1WS0X6V).
- **YAML format:** stage YAML additions, moves, and deletions before running
  `python3 scripts/check-yaml.py --write`. It uses the pinned Yamark and formats until its check
  passes. The formatter can need a second pass for a flow mapping or sequence. CI checks tracked
  `.yaml` and `.yml` files with the same script. The generated `pnpm-lock.yaml` and
  `.github/workflows/release.yml` are excluded (D97, D98).
- **When you change a decision:** mint an id with `python3 scripts/decision-id.py` and add
  `docs/decisions/<id>.md` using the [MADR outline](./docs/decisions/README.md#write-a-record).
  Do not edit a decision file that is already there, except to correct a
  broken relative link (D01M97554M5GE1XD815V74FAA40). Update the owning
  design doc, and update `plan.md` §4.7/§8/§10 if affected.
- **Sources:**
  - Prefer primary sources. Many vendor docs sites are blocked in cloud sessions; read their GitHub
    repos instead (see [docs/research-log/environment.md](./docs/research-log/environment.md)).
  - Label secondary or unverified claims as such.
  - Put sources at the end of each design doc.
- **No time estimates** in any document (D25).
- **Verify what you can:**
  - Runnable examples (OpenFGA models, plugin manifests, skills) must be run or validated before they
    are committed. Record the result in a new file, `python3 scripts/research-log.py new "Title"`;
    never in one shared file, which every open branch would conflict on.
  - When you change the reference portal, run its three checks (`mise run check:reference:schemas`,
    `mise run check:reference:outputs`, `mise run check:reference:authz`) and regenerate outputs
    with `python3 tools/reference.py --write` only after reviewing the diff.
- **Plugin changes:** validate `plugin.json`/`mcp.json` against the official 1.0.0 schemas, and every
  skill with `skills-ref validate`. Use `"license": "MIT"` (D88).
- **Writing style:** state conclusions first, then evidence. Prefer tables for comparisons. Keep docs
  self-contained, with relative links that resolve. Use the [SDK documentation comments guide](npm/site/src/content/docs/maintainers/sdk-docs.md)
  for public Rust and npm declarations.
- **The box and the tools** ([seikika-and-tools.md](./docs/design/seikika-and-tools.md),
  D01M7ZRAJT47W11X5X3FEJ6QTX8). Seikika is a box for tools, not a wrapper or a factory:
  - Every design doc and package README says whether it is about the box (carrying, pinning,
    running, remembering, reporting, distributing) or a tool (an existing tool, a fitting, a jig,
    or a standalone tool).
  - A tool in the box must still work when taken out: the same command, its own config file, the
    same findings.
  - Before adding an extractor to a Seikika connector, say why no existing tool, framework plugin
    or standard slot (SARIF, NDJSON, JUnit) covers the fact.

## Charter goals (D33–D35)

These design constraints support the [project charter](npm/site/src/content/docs/philosophy/index.md). Check new designs against all three.

1. **Simple deployment:** one container image plus Postgres (Cloud Run or equivalent); custom UIs and
   action code ship inside the image.
2. **Agent SDLC, in four layers (D63, D87):** agents can plan, build, test, deploy and monitor at every
   layer, with the maturity of regular software engineering:
   - *maintainers* build and verify Seikika in isolation, with executable exit criteria;
   - *package authors* test packages and connectors against released Seikika versions, then distribute them;
   - *operators* change a portal with validate → test → plan → preview → deploy → verify;
   - *users* build apps on stable, versioned API/MCP contracts with reproducible reads.
3. **Replaceable components:** Astro and Vue, OpenFGA packaging and the derived-state engine are defaults
   behind Seikika-owned contracts, not lock-ins. Respect the sprawl budget (D45).

## Parallel work: independent tracks

These Phase 0 spikes and v1 milestones ([docs/v1-spec.md](./docs/v1-spec.md) §3) can be taken by separate agents with few interactions. Coordinate through `docs/decisions/`. Design
docs put their current v1 design first and keep deferred material in a labelled appendix; where a status banner remains, it wins.

| Track | Scope | Primary docs |
|---|---|---|
| Derived state | Full-recompute pipeline from a real manifest behind `DerivedState`; `plan` as two recomputes + diff; extend `experiments/derived-state-scale` | incremental-computation, technology-critique §7–8 |
| Authorization | OpenFGA inside one container: co-process vs c-archive (Q11); tuple view; conditions and wildcards; `.fga.yaml` corpus through `Authorizer` | authorization |
| Deployment | One image on Cloud Run + Cloud SQL with a UI bundle and an in-image connector that carries out actions; instance-based billing; rollback by image | plan §6.2 |
| Maintainer SDLC | Keep the check pyramid green and fast; raise the Seikika-for-Seikika scorecards (`scripts/self-portal.sh`); property tests over generated portals; acceptance scripts for M5–M6 | maintainer-sdlc, verification, developer-velocity |
| Operator SDLC | `seikika dev` / `plan --remote` / `build` / `verify` / preview deploys; dev-loop benchmark with SLOs | sdlc, developer-velocity |
| User SDLC | Per-portal OpenAPI + typed clients; service identities; generated user plugin; stability and deprecation policy | user-sdlc, agent-plugins |
| Connectors & actions runtime | Control channel (stdio / long-poll) with scoped refresh and completion; action run lifecycle with preview tokens and postcondition verification; actions as connector commands (D01M93WWPNRQ4ZACJ7HX61CPY54) and GitHub Actions executors | connector-control, action-runs |
| Expressions | CEL conformance (Q10); fixture-based output validation against JSON Schemas | extensibility |
| Config | Canonical manifest, `include`, `seikika validate`; the `@seikika/manifest` builder from the prototype in `experiments/typescript-builder` | typescript-builder, v1-spec §5 |
| Frontend | Minimal UI pages and view endpoints; UI extension contract; shared Vue kit (`@seikika/ui`, Storybook 11); one non-React bundle through the same contract | minimal-ui, frontend |
| Verification | Differential tests (Rust vs SQL, OpenFGA vs SQL); property catalogue | verification |
| DX Benchmarks | Pre-registered agent A/Bs on open-source forks against the strongest alternative; a shared harness; blinded adjudication; the catalog in `.seikika/benchmarks/` | dx-benchmarks, repo-value |
| Backstage parity audit | D47: Phase 1 features vs Backstage 1.57 + plugins | technology-critique §4 |
| GitHub Apps example | Verify Q8 against the GitHub API | examples/approved-github-apps |
