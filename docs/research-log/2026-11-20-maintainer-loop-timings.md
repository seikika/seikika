---
date: 2026-11-20
commit: 33cdd11e1a
---

# Maintainer loop timings

**Context:** 4 vCPU container, warm caches, after M4

Rebuild after editing `seikika-derive` 2.1 s, `seikika-api` 1.4 s; `cargo test` 3.6 s (30 tests); `cargo clippy --all-targets -D warnings` 4.7 s; `seikika test examples/reference-portal` 0.2 s; `scripts/m4-acceptance.sh` 7.9 s; `scripts/validate-parity.py` 25 checks, 0 mismatches. Recorded in [design/maintainer-sdlc.md](../design/maintainer-sdlc.md) §3
