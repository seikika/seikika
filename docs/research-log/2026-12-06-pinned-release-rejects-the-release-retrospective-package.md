---
date: 2026-12-06
---

# Pinned release rejects the release-retrospective package

- **Why:** a repo-health review found the scheduled *Release retrospective audit* red on `main`
  (four failures in a row, from run 47098873602 to run 47682424193). No pull request had failed,
  because the audit runs a pinned released Seikika and only on a schedule or a release merge.
- **Cause, reproduced:** `.github/workflows/release-retrospectives.yml` pinned `seikika-version: 0.4.0`.
  `packages/release-retrospective/fragments/release.yaml` gives its rubric criteria `examples:`,
  which later releases accept. With the v0.4.0 release binary (SHA-256 verified against the release's
  `.sha256` asset), `seikika validate .seikika/release-retrospectives` exits 1 with
  `Additional properties are not allowed ('examples' was unexpected) [schema]` on three criteria:
  the same error as the failed runs.
- **Fix, checked:** with the v0.6.0 release binary, `seikika validate .seikika/release-retrospectives`
  reports 0 errors and `seikika test packages/release-retrospective/tests` passes 1 of 1. The pin is
  now 0.6.0.
- **Guard:** a `pinned-release` job in `ci.yml` reads the pin from the audit workflow, installs that
  release with `actions/setup` and runs the same two commands, and `merge-readiness` requires it. A
  package change the pinned release rejects now fails its pull request. actionlint 1.7.12 and zizmor
  1.32.0 (offline) report nothing on the changed workflows.
