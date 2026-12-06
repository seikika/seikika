---
date: 2026-11-20
commit: 12f90c26a8
---

# Connector standards

**Context:** D73

`workspace` emits one `connector` record per `crates/seikika-connector-*/Cargo.toml` (description, crate docs, `run_stdio`/`run_remote`, `snapshot_complete`, `not_found`, documented kinds, `#[test]` count, CI lines that name the binary, secret shapes outside `#[cfg(test)]`). `maintainer-connector`: github, runner and workspace at gold; git-files and scim at bronze (no unit test). Push-only scim is exempt from snapshot and `not_found`. Fixtures: focused at gold, partial at bronze, unsafe at none. New rules and the scorecard are meta gold. `seikika test portal` 46/46. Workspace conformance 16/16 (connector resync: 5 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: Airbyte acceptance tests, a Singer sync, or Ocean `sail`
