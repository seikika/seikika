---
date: 2026-12-06
---

# Parallel test runs and stale build outputs

Measured on a 4 vCPU cloud container with warm caches, from `main` at `7e68d7f9`.

| What | Result |
|---|---|
| `cargo test --no-fail-fast` | 106 s and 98 s; 86 test binaries in turn, of which `evolution` (19 s), `seikika-connect-core` unit tests (15 s), `catalog` (13 s) and `component_tree` (10 s) take 56 s |
| `cargo nextest run --no-fail-fast` (cargo-nextest 0.9.152) | 50 s and 51 s; 930 tests, the same single failure as `cargo test` (the Landlock sibling test as root, fixed separately) and nothing else |
| Installing cargo-nextest with `cargo install --locked` | 142 s |
| Relinking the 17 `seikika-cli` integration test binaries after touching `main.rs` | 5.5 s. Merging them into one binary would save little, so they stay |
| `target/` after one long session | 49 GB, 32 GB of it executables an edit had replaced; on a 22 GB target, `scripts/clean-target.py` freed 8.0 GB in 217 stale executables and incremental sessions, and `cargo test --no-run` afterwards rebuilt nothing |

`scripts/test_clean_target.py` checks that only replaced executables and incremental sessions go, and that every library stays.
