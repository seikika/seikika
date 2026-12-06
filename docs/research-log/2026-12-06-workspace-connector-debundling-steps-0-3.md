---
date: 2026-12-06
---

# Workspace connector debundling, steps 0-3

[design/workspace-debundling.md](../design/workspace-debundling.md) §7
(D01M94HAJTXVYWXFT058HMQYGA6).

- **Record parity.** A baseline worktree at `9527d74` and the split build read `.seikika`. Every
  baseline `builtin:workspace` record came back unchanged from the new `builtin:workspace` and
  `builtin:maintainer` together, including the `hasStatus`, `hasSources` and `missingDecisions`
  fields the Doc kind now takes from the `maintainer/doc-conventions` record. The only differences
  came from files this change edits. The `seikika-assessments` records matched apart from citations
  rewritten to the moved files.
- **Conformance.** `seikika connector test` passed for `workspace` (32/0) and `maintainer` (25/0)
  on `.seikika`, `seikika-assessments` (18/0) on `.seikika`, and `children` (17/0) on
  `examples/federated-actions/org` with `seikika-connector-federation`. CI runs the same lines.
- **Moved keys.** A workspace config that still sets `portals`, `githubOrg`, `assessments`, `skills` or
  another moved key fails at start-up, and names the connector that now reads it. A unit test
  in the workspace crate checks this, and the `moved-keys-fail-loudly` guard measures it.
- **Self-portal.** `seikika report .seikika --skip runner,github-actions --baseline
  .seikika/results.json`, run with scorecard 5.7.0 and osv-scanner 2.7.1 installed: no
  regressions. The update only adds rows: the three new crates and both new connectors are gold,
  the six new guide pages are gold, and the design doc is silver. `maintainer-openssf` is
  unchanged. bats 1.12.0 could not be downloaded (codeload.github.com answered 403), so it ran
  without it.
- **Workspace checks.** `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`,
  `pnpm check:coupling` (0 findings), `scripts/m5-acceptance.sh`, `seikika validate` on every
  portal, and `seikika test` on `.seikika` (224 passed) and each `packages/*/tests` portal all
  passed. `cargo test` passed 886 tests with `--skip a_confined_connector_cannot_read_a_sibling`.
  That Landlock test fails on the baseline worktree too, because this container's kernel does
  not confine the connector. `seikika test examples/reference-portal` needs an OpenFGA binary,
  which this environment lacks.
- **Guide screenshots.** `npm/report-ui/scripts/connector-captures.mjs` captured the federation
  guide from `examples/github-org-federation` and the assessments guide from
  `packages/meta-scoring/tests`. The github-org-federation fixtures have no assessments, so that
  example could not serve both.
