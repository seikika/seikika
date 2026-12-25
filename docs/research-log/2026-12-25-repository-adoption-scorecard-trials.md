---
date: 2026-12-25
---

# Repository adoption scorecard trials

The [success criteria and iteration record](../../packages/repo-adoption/TRIALS.md)
cover repository operators. The [package](../../packages/repo-adoption/README.md)
runs against the local model and language inventory. No additional producer
or remote service was necessary. The [trial](../../scripts/repo-adoption-trial.py)
uses the existing Git, Python and Seikika toolchain for local verification.
The source baseline was `bdf81e22`, with Seikika 0.17.0 built from this checkout.

## Why these boundaries

- The [standards graph](../../crates/seikika-cli/src/standards_graph.rs)
  already requires both outcomes on one rule to credit a model family.
  Require evidence on Rule and Scorecard. A team with equivalent checks
  can meet the same boundary as a meta-scoring consumer.
- [Language resolution](../../docs/design/file-resolution.md) and
  [capability coverage](../../packages/capability-coverage/README.md)
  distinguish assignment from completed evaluation. A job can evaluate a
  file and report a genuine defect. That counts as reach.
- The [reserved model](../../crates/seikika-model/reserved/kinds.yaml)
  supplies fixtures, mappings, citations and rubric status. The
  [tool guidance](../../docs/design/seikika-and-tools.md) informed the
  choice to review existing outputs before introducing more collectors.
  Counting scripts alone penalizes an appropriate extension and misses
  duplicated policies in YAML.

## Verification

Run from the source root with the matching binaries on PATH.

```sh
seikika validate packages/repo-adoption/tests
seikika test packages/repo-adoption/tests
seikika describe portal packages/repo-adoption/tests
python3 -B scripts/repo-adoption-trial.py
python3 -B packages/package-contract/inspect-packages.py . --packages packages/repo-adoption --guides npm/site/src/content/docs/packages
pnpm --silent verify:package repo-adoption
```

Ten assertions cover seven synthetic portal records. The CLI classified
five rules as measured and six as judged. Every rule had both fixture
outcomes. The package contract reader found two valid examples and no
parameter, program or file leaks. Ruff and Yamark passed. Coverage.py
executed all 92 statements in the trial with one partial branch at the
entry guard.

For a third consumer, insert this include into a temporary sibling of
`.seikika/seikika.yaml`, retaining its other includes.

```yaml
include:
  - package: ../packages/repo-adoption
    with: {portalName: seikika, track: standards}
```

The temporary manifest validated with 51 includes and 454 fixture messages.
For a bounded report, use `seikika report PATH --plan-inputs` and pass
`--skip` for every listed connector except `seikika`,
`seikika-assessments`, `seikika-languages` and `maintainer-python`. The
first run also skipped Python and correctly failed its required coverage.
With Ruff 0.14.0 and the proposed roster, 236 of 236 Python subjects were
evaluated and the report exited successfully. The local portal earned
bronze. All five measured checks passed and the review was missing.
The two other described portals could not borrow the local inventory.
This was an isolated adoption check. Other jobs were skipped, comparison
subjects were unavailable and the repository ratchet was not run.

## Open findings

A clean starter without a track or any assessments still reports the
missing track, unexercised rubric and missing independent reviews. The
single-checkout fixture inventory binds to only one portal, so
`meta-scorecard/fixtures-reach-every-level` still flags bronze and silver.
The live consumer trial exercises those intermediate levels separately.
Retain that distinction until independent checkout scenarios can receive
fixture credit without sharing inventory. No fixture review ships as
a real operator assessment.

## Adoption in the maintainer portal

On 2026-12-25 the proposed checkout based on bdf81e22 added the package to
the standards track. The operator owns `portal:seikika`. Describing the starter
and reference manifests does not supply their local inventories. The new
`reviewScope` binds the checklist and its brief to the same decision.

The first control could earn gold by quoting `languages:` for all five
decisions. The revised trial repeats that shortcut with five different
reasons. It stops at bronze. Changing the evidence restored gold in the
synthetic control. Distinct text alone cannot establish relevance.

### Reach at review time

Read the inventory with `seikika resolve --records`, then resolve the
tracked and nonignored regular files in batches with `seikika resolve -- PATHS`.
Join each profiled programming path to its units and the following check
outputs by exact path. Compare the distinct path count per language with
`standardScopeFiles`. The review found 1,604 paths in 131 unit and language
pairs. All 81 units with programming files in scope had evaluated paths.
The other 36 units were configuration, content or test inputs without
eligible programming files. Unit memberships overlap. Never sum their
counts as independent files.

| Files | Check run on this candidate | Observed boundary |
| --- | --- | --- |
| 536 Rust | rustfmt 1.97 with edition 2024, child traversal disabled, output to stdout per path | All parsed. Formatting equality and runtime behavior are separate questions. |
| 490 Python | Ruff 0.14.0 with the repository configuration and explicit paths, `--show-files` then `--ignore-noqa` | 24 paths with findings, all in experiments. The narrower maintainer roster has 236 entries. |
| 251 JavaScript and 200 TypeScript | TypeScript createSourceFile with the file path and latest script target | No parse diagnostics. This includes the two declaration files outside the ESLint run. |
| 99 Shell | ShellCheck 0.11.0 on resolved paths | 21 paths with diagnostics including two unspecified dialects. Both passed a second check in Bash mode. The CI shell selection passed its own checks. |
| 6 Dockerfiles, 6 Go, 11 OpenFGA, 1 Perl and 2 jq | `python3 -B scripts/language-checks.py --records` | All five counts matched. No findings. |
| 1 Lean and 1 Just | Lean 4.19.0 with warnings as errors, Just 1.59.0 JSON dump | The interval proofs checked. The task-runner fixture parsed, including its intentionally discouraged settings. |

Two extensionless scripts under `experiments/security-ab/data` escaped the
first shell glob. Checking the resolver's list closed the gap. The separate
frontend run evaluated 539 npm scripts and components, 17 manifests and 21
stylesheets. The receipt for the programming paths includes their SHA-256
digests, unit IDs, checks and results. The CSV digest is
`d7e1b986bb777161a9db65a6f57518c3d9c90516e254f17872b695b88365b469`.
Regenerate evidence after source, membership or tooling changes. These are
point-in-time checks. CI does not run the wider experiment sweep.

### Delivery control

In a fresh copy of the starter, set a team catch-all in CODEOWNERS and
record a baseline with README and LICENSE present. Adding `/docs/ @alice`
failed `repo-hygiene/owners-are-teams`. Replacing that entry with a team
restored the original baseline without updating it. In the self portal,
skipping the required Python producer exposed the missing population.
The independent pilot and the required producer exercise different failures.

### Reading the result

The live local report gave `portal:seikika` gold on all eleven onboarding
checks. It skipped the two example portals. The scoped fixture test instead
expects bronze on incomplete inputs and skips the demo. All eleven rules,
the rubric and the three new assessment records reached gold on their
respective meta cards.

The separate `meta-scorecard` result for this definition is silver. A
static fixture set supplies one checkout inventory, so the local portal
cannot show every rung at once. The package fixture demonstrates gold and
the consumer trial asserts silver when the web check has no run. Do not
share the inventory with a sibling to fill this gap. A future test runner
could combine evidence from independent fixture sets. The existing
`portal-quality` finding about Example prerequisites also remains open.

### Independent fixture sets

The first run above used a single inventory. With the new suites the old
binary failed both extra expectations. The rebuilt CLI ran all twelve
assertions. The same portal ID reached bronze without a review, silver
with an unresolved maintenance decision and gold when all decisions
passed. Removing a named inventory's records left its subjects missing.
A failing assertion withheld the entire set's score evidence from a
consumer. The existing meta-scorecard now reaches gold without a waiver.

The follow-up inventory covers 1,605 paths, including 537 Rust files.
I resolved and checked all seven changed Rust paths with rustfmt and
verified the remaining files against the previous receipt. The unit and
language pairs stayed at 131. The updated CSV digest is
`12fa804cf5fa3d9c41d6857caa59d4c9ba07a17ef0091ea2258a6c49e3f55a26`.

### Remaining local fixture gaps

On top of `265a59bf`, compare the levels and fixtureLevels on every local
scorecard with `seikika describe scorecards .seikika`. The original review
found 20 missing levels across 17 definitions. The handoff and release sets
exercise those boundaries with 20 assertions. Each assertion checks both
the resulting level and a rule that explains it. The two product records
in each set supply the comparisons required by the same portal manifest.

The first repository case missed its target because the rollup excludes
demo paths. Using the watched plugin under `plugins/roll` showed that a
path outside its directory holds both the plugin and repository at silver.
All 82 local definitions now have examples for every level. The two
Backstage comparison cards with crowded levels are a separate issue.

After updating the branch I checked the 15 programming paths changed
upstream with the same language tools. The checkout still has 1,605
programming paths. The assessment retains the original review date.
