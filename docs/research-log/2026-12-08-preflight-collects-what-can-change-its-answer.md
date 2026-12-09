---
date: 2026-12-08
---

# Preflight collects what can change its answer

This entry records an evaluation for friction report
[#573](https://github.com/seikika/seikika/issues/573). The implementation it measured was not
merged: [#586](https://github.com/seikika/seikika/pull/586) fixed the same friction on `main` first,
so the timings below describe that unmerged branch, not the shipped preflight.

## Question

Is `seikika skills preflight PATH --portal .seikika` worth calling before an edit? That depends on
three things: it must answer, it must answer quickly, and the answer must name standards that an
agent would otherwise miss.

## Method

- **Sample.** 30 files drawn with seed 573, two per top-level area, from the files changed by the
  last 14 merged pull requests (#512 to #571) that still exist. Two more were hand-picked because a
  session skipped preflight on them: `npm/report-ui/src/lib/standing.ts` and
  `crates/seikika-cli/src/install.rs`.
- **Arms.** The pre-fix binary built from `main` at f9a4d6f (full collection), then the fixed binary
  (two rounds), one call per file, run sequentially from the checkout root. Both used the same
  connector binaries, ruff 0.14.0, PyYAML, and the CI report action's skip policy
  (`runner,github-actions`).
- **Equivalence.** The two JSON answers are compared with `snapshot`, `coverage` and
  `collectedConnectors` removed.
- **Machine.** Debug build in a cloud container.
- **Equivalence caveat.** `sourceRevision` is also left out. Commits landed while the baseline
  ran, so `HEAD` differed between the arms. `manifestDigest`, which covers the portal, was equal
  for every file.

## Results

**Speed.** Both arms answered all 32 calls with exit 0, and all 32 answers are identical.

| Arm | Median per file | Range | Whole sample |
|---|---|---|---|
| Full collection (before) | 113 s | 101–126 s | 60.0 min |
| Two rounds (after) | 26 s | 25–126 s | 18.8 min |

- **29 of 32 files** took 25–30 s, 4.3 times faster.
- **The other three** are `npm/ui-kit/package.json` and two `packages/*/seikika-package.yaml`
  files, and they stayed at 120–126 s. Their subjects are scored by the coverage connectors, and
  the campaign `raise-line-coverage` spans Crate, StandardPackage and PackageJson. Preflight
  reports that campaign's progress, so those collections are needed.
- **The floor** is the `workspace` connector itself: every lookup needs the file walk, and on
  this repository it takes about 20 s.
- **The first failure is gone.** In the first measured call, on `npm/report-ui/src/lib/standing.ts`,
  a missing PyYAML in the unrelated CI task-runner connector ended the full collection with exit 2
  after 205 s. The two-round lookup never runs that connector for this file.
- **The end-to-end test reproduces it.** `preflight_runs_only_the_connectors_that_can_change_the_answer`
  in `crates/seikika-cli/tests/authoring.rs` uses a broken runner in a temp portal: the pre-fix
  binary exits 2 and the fixed one answers.

**Whether the answer is worth reading.** For 18 of the 32 files, preflight names standards that
apply to the file itself. Examples: CI workflows get `maintainer-ci-security`, `-reliability` and
`-speed` plus the `ci-security-gold` campaign. Shell scripts get `maintainer-shell` and the
`maintainer-shell-review` rubric. `Cargo.lock` gets `maintainer-advisories`. Standard packages get
the `published-package` consumer check. For one more file, `docs/questions.md`, the correct
answer is that it is a subject but every standard is *outside*. The other 13 answers are empty:

| Why empty | Files | Correct? |
|---|---|---|
| Generated or out of policy | the two `.changeset/*.json`, `.seikika/results.json`, `npm/ui-kit/CHANGELOG.md`, `experiments/package-registries/resolve.py` (experiments are not maintained Python) | Yes |
| Gated by something preflight does not read | `.seikika/assessments/...yaml` (`seikika assess check`), `examples/port-federation/seikika.yaml` (an example portal with its own tests) | Partly: the `coverage` note says so, but names no command |
| Governed by the enclosing crate or package, not as a subject of its own | `crates/seikika-cli/src/install.rs`, `npm/report-ui/src/lib/standing.ts`, `npm/report-ui/src/views/ReportCard.vue`, `npm/report-ui/scripts/connector-captures.mjs`, the workspace `Cargo.toml` | **No.** Editing `install.rs` can fail the `seikika-cli` crate's function-length and test rules, yet preflight says nothing |
| Not collected by this portal | `crates/seikika-surface-port/README.md` (the `docs` globs omit `crates/*/README.md`) | No: a portal coverage gap |

**Conclusion.** Preflight is now worth calling for files that are subjects themselves: docs,
site pages, scripts, workflows, schemas, lockfiles, manifests and packages. That was 18 of the 32
files changed in recent pull requests, and each call now takes about 26 s instead of about 2
minutes. It is not yet worth calling for source code, the bulk of most edits. It reports direct
subjects only, so a `.rs`, `.ts` or `.vue` file gets an empty answer even when its crate's or
package's standards apply. Reporting the enclosing subjects is the next change that would make it
worth calling there.

## Sample and timings

| File | Old (exit, s) | New (exit, s) | Same answer | Applies | Pending | Rubrics | Consumer checks | Definitions |
|---|---|---|---|---|---|---|---|---|
| `.changeset/output-digests.json` | 0, 122 | 0, 26 | yes | - | - | - | - | - |
| `.changeset/release-plan.json` | 0, 125 | 0, 26 | yes | - | - | - | - | - |
| `.github/workflows/ci.yml` | 0, 113 | 0, 26 | yes | maintainer-ci-security, maintainer-ci-reliability, maintainer-ci-speed | - | - | - | - |
| `.github/workflows/pages.yml` | 0, 115 | 0, 26 | yes | maintainer-ci-security, maintainer-ci-reliability, maintainer-ci-speed | - | - | - | - |
| `.seikika/assessments/crate-design/crate/seikika-store.yaml` | 0, 126 | 0, 27 | yes | - | - | - | - | - |
| `.seikika/results.json` | 0, 118 | 0, 28 | yes | - | - | - | - | - |
| `CHANGELOG.md` | 0, 115 | 0, 25 | yes | maintainer-docs | - | - | - | - |
| `Cargo.lock` | 0, 107 | 0, 26 | yes | maintainer-advisories | - | - | - | - |
| `Cargo.toml` | 0, 108 | 0, 26 | yes | - | - | - | - | - |
| `actions/report/install.sh` | 0, 107 | 0, 25 | yes | maintainer-shell | - | maintainer-shell-review | - | - |
| `crates/seikika-surface-port/README.md` | 0, 108 | 0, 27 | yes | - | - | - | - | - |
| `crates/seikika-model/schema/manifest.schema.json` | 0, 105 | 0, 26 | yes | maintainer-schema | - | - | - | - |
| `docs/questions.md` | 0, 116 | 0, 25 | yes | - | - | - | - | - |
| `docs/design/federated-storage.md` | 0, 117 | 0, 27 | yes | maintainer-docs | - | - | - | - |
| `examples/port-federation/seikika.yaml` | 0, 115 | 0, 29 | yes | - | - | - | - | - |
| `examples/port-federation/README.md` | 0, 115 | 0, 26 | yes | maintainer-docs, maintainer-example | - | - | - | - |
| `experiments/package-registries/resolve.py` | 0, 115 | 0, 25 | yes | - | - | - | - | - |
| `experiments/package-registries/README.md` | 0, 117 | 0, 26 | yes | maintainer-docs, maintainer-example | - | - | - | - |
| `mise.toml` | 0, 113 | 0, 25 | yes | maintainer-task-runner | - | - | - | - |
| `npm/report-ui/scripts/connector-captures.mjs` | 0, 106 | 0, 25 | yes | - | - | - | - | - |
| `npm/report-ui/src/views/ReportCard.vue` | 0, 103 | 0, 26 | yes | - | - | - | - | - |
| `npm/site/src/content/docs/concepts/federation-evolution.md` | 0, 104 | 0, 30 | yes | maintainer-site | - | - | - | - |
| `npm/site/src/content/docs/connectors/port/capabilities.mdx` | 0, 108 | 0, 29 | yes | maintainer-site | - | - | - | - |
| `npm/ui-kit/package.json` | 0, 119 | 0, 126 | yes | maintainer-package, maintainer-sdk-docs, maintainer-module-coupling | - | - | - | - |
| `npm/ui-kit/CHANGELOG.md` | 0, 120 | 0, 26 | yes | - | - | - | - | - |
| `packages/languages/seikika-package.yaml` | 0, 112 | 0, 124 | yes | maintainer-standard-package | - | - | published-package | - |
| `packages/openssf-scorecard/seikika-package.yaml` | 0, 113 | 0, 120 | yes | maintainer-standard-package | - | - | published-package | - |
| `scripts/test_ci_changes.py` | 0, 112 | 0, 25 | yes | maintainer-python | - | - | - | - |
| `scripts/test-action-install.sh` | 0, 110 | 0, 26 | yes | maintainer-shell | - | maintainer-shell-review | - | - |
| `tests/shell/release-installer.bats` | 0, 112 | 0, 26 | yes | maintainer-shell | - | maintainer-shell-review | - | - |
| `npm/report-ui/src/lib/standing.ts` | 0, 106 | 0, 26 | yes | - | - | - | - | - |
| `crates/seikika-cli/src/install.rs` | 0, 101 | 0, 26 | yes | - | - | - | - | - |

## Reproduce

Build the pre-fix binary from f9a4d6f and the fixed one. Then run each over the 32 paths above
from the checkout root, with `SEIKIKA_CONNECTORS_DIR` pointing at the same connector binaries:

```sh
seikika skills preflight PATH --portal .seikika
```

Compare the JSON answers without `snapshot`, `coverage`, `collectedConnectors` and
`sourceRevision`.
