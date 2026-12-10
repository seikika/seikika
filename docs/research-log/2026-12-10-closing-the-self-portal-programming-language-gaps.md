---
date: 2026-12-10
---

# Closing the self portal programming language gaps

The maintainer and operator pilot found 33 eligible files across seven
programming languages. This rollout assigned standards to 23 files and
reviewed the other ten individually. The self portal enables the language
standards ratchet. [Decision](../decisions/D01M9EMC19BJJWKMAD4QSF8HJ4G.md)

| Language | Assigned | Excluded | Evidence or reason |
| --- | ---: | ---: | --- |
| Dockerfile | 6 | 0 | External `FROM` images require SHA-256 digests. All six had pins. Build and deployment checks remain the evidence for image behavior. |
| Go | 3 | 6 | `gofmt` covers the maintained SDK, Grafana command and protocol fixture. The existing SDK CI job also runs vet and tests. Six exact paths preserve the source of the recorded C-archive and OpenFGA versus SpiceDB measurements. |
| OpenFGA | 11 | 1 | The pinned `fga model validate` checked the real models, including those used in replays. `graphifyignore.openfga` contains Graphify ignore patterns. The existing reference tuple tests cover the authorization decisions they exercise. |
| Perl | 1 | 0 | The raw connector passed all 17 Seikika protocol conformance checks. |
| jq | 2 | 0 | Both filters feed the reproducible fleet coverage comparison. The replay matched all 11 saved case outcomes. |
| PLpgSQL | 0 | 2 | `test.sql` is part of the rejected durable workflow prototype. `postgres_seed.sql` supplies synthetic rows for the Postgres federation load measurement. |
| Ruby | 0 | 1 | The scanner is input in the package-contract package's synthetic repository. |

The new scorecard uses the same resolver exclusions as file preflight. Its
independent check count must match the reserved Language record's eligible
file count. This exposes a source file whose form was missed by a checker.
The Go formatter and OpenFGA CLI use the tool versions already selected for
the SDK CI and reference model jobs. The checks reuse the Go toolchain
(BSD-3-Clause), OpenFGA CLI (Apache-2.0), the system Perl and jq, and the
repository's existing protocol and replay commands.

Run the conformance checks from the checkout root after the self-report tool setup.

```sh
python3 scripts/language-checks.py
```

The self portal validated and passed 230 fixture assertions. The direct
checks found zero failures across 23 files, and the reference OpenFGA suite
passed 16 checks and three list-object assertions. The pinned Go SDK vet
and test commands exited successfully. A disposable portal copied the self
portal's enforcement setting and rejected a newly added Ruby file with no
standards assignment. The self-portal ratchet preview found zero regressions
with the standard CI connector skips.

## Review rule coverage

Open Code Review 1.14.9's preview initially skipped all 11 OpenFGA models
as unsupported extensions. The project now explicitly includes them and
sets review rules for the checked languages. Existing Rust and shell
checklists still supply their language-specific guidance. The self-portal
profiles expose the same checklists in preflight.

I enumerated the tracked and nonignored working-tree files, kept the
resolver's profiled and unprofiled programming paths, and joined those paths
against `ocr scan --preview --format json` and
`ocr delegate rule --format json --commit HEAD`. A path counted only if the
preview selected it and the delegate returned a project rule. All 1,164
eligible paths across the 11 languages met both conditions.

`seikika skills preflight PATH --portal .seikika` returned at least one
explicit standard and a review checklist for a representative file in
each of the 11 languages. For all five languages covered by the new
scorecard, preflight also returned an applicable scorecard row via the
language. The preflight runs skipped the CI run, runner and SDK documentation
connectors while checking the local file policy.

## Monorepo verification

A disposable Git monorepo imported one package that supplied a Python profile
and its scorecard. Its component manifests set `languages.root: ..`, and local
dialects augmented the imported profile without redefining the package.
Preflight resolved the imported scorecard for a nested file and the local
dialect supplied its tool. A future path with an inherited Git language
attribute resolved before the file existed.

The live report for 41 portals preserved each source's scores. A child ratchet
rejected a newly added Ruby file, and the sibling's own ratchet passed. A
separate nested portal installed the policy from a tagged local Git mirror
and passed a frozen install. Preflight loaded the pinned package with the
mirror unavailable. Validation rejected a conflicting local standards list.

The first run exposed two inventory boundaries worth testing. A child missed
Git attributes defined above its scoped language root. A Git-ignored component
could also fall back to a disk walk when Git returned an empty list. The
resolver now applies inherited attributes with Git-relative patterns, and the
workspace walk preserves an empty Git inventory. The CLI and walker tests
cover both cases. The live resolver also returned an empty language inventory
for a component whose only source file was ignored.

A second layout published 28 portals in a single chain. The flattened
`sourceTree` retained the component parent indices and repeated Python
identities. An uncovered Ruby file failed only in the leaf that owned it.

## Sources

- [Initial language audit](2026-12-09-standards-for-every-detected-programming-language.md) · [Self-portal profiles](../../.seikika/seikika.yaml) · [Language scorecard](../../.seikika/standards/language-checks.yaml)
- [C-archive measurement](../../experiments/build-cost/README.md) · [OpenFGA and SpiceDB comparison](../../experiments/openfga-spicedb-compare/README.md) · [Durable schema decision](../decisions/D01M938EYJJEDCA61SXAB3YS1F7.md)
- [Go SDK job](../../.github/workflows/ci.yml) · [Perl connector harness](../../extensions/connectors/tests/check.py) · [Fleet coverage replay](../../experiments/gitlab-fleet-ci/coverage/README.md)
