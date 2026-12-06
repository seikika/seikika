---
date: 2026-11-20
commit: 5e44b684cd
---

# Dependency standards

**Context:** D74

`workspace` emits one `dependency` record per direct normal Cargo dependency (requirement, users, `Cargo.lock` versions and sources, `[workspace.dependencies]` membership). Dev-dependencies are excluded. `maintainer-dependency`: 16 gold, `regex` and `walkdir` silver (shared, not inherited), `sha2` (`0.10.9` and `0.11.1`) and `syn` (`2.0.119` and `3.0.10`) bronze. No git source and no wildcard. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 49/49. Workspace conformance 17/17 (dependency resync: 20 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: `cargo deny`, RustSec, OpenSSF Scorecard
