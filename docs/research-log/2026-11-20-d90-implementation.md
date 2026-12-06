---
date: 2026-11-20
commit: 340c025502
---

# D90 implementation

**Context:** releases, executable connectors, tools, packages

`dist plan` (0.34.0, checksum-verified download): 6 apps × 5 targets; release.yml actions pinned by SHA (zizmor high 21 → 4, the rest from dist's template); image.yml clean under actionlint and zizmor (not run: no tag cut). `crates/seikika-cli/tests/install.rs` against a local release server: pin, install, doctor, tampered archive refused. A git package by hand: `SEIKIKA_GIT_URL=file://…` clone at `v0.1.0`, content hash pinned, `with: {failRateBronze: 15}` reaches the rule's CEL, tampering refused by `validate` and `install --frozen`. `packages/github-actions` extracted from S4S: ratchet identical; 9 package expectations pass

**Notes:** Rule names that embed a threshold (`fail-rate-under-20`) read wrong once parameterised; rename when the package is next versioned. CI tools now download by SHA-256 instead of `go install`
