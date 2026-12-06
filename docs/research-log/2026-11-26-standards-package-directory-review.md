---
date: 2026-11-26
pr: 140
commit: ab60efa83f
---

# Standards package directory review

- Compared Backstage, GitHub Marketplace, Artifact Hub, OpenTofu Registry, and Gatekeeper on the path from package discovery to a verifiable result. [Package directory research](../audits/package-directory.md)
- Ran `seikika validate` and `seikika test` for all nine package test portals. Copied each guide's YAML include into a disposable repo portal, fetched the pinned source with `seikika install`, verified the lock with `seikika install --frozen`, and checked the expected scorecards with `seikika report -o json`. The runs used Seikika 0.2, local sample repositories, the package's tool versions, Semgrep 1.163.0, and Prometheus `promtool` 3.5.0. The GitHub Actions example scored workflows and action dependencies with live run history skipped. The SRE example checked the readiness adapter with sample evidence and skipped the optional live health adapter.
- Built the docs and ran the Pages smoke test. It compares directory cards and sidebar links with the package manifest paths. The maintainer portal has passing and failing fixtures for the new public-guide rule.
