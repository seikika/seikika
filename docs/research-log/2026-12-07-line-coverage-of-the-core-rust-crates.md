---
date: 2026-12-07
---

# Line coverage of the core Rust crates


On Linux x86-64 (4 CPUs) with Rust 1.97.0 and its `llvm-tools` component, `python3 scripts/rust_coverage.py` ran each crate's `cargo test --locked -p CRATE` with `-C instrument-coverage`, listed the test binaries with `--no-run --message-format=json`, merged the profiles with `llvm-profdata merge -sparse` and exported LCOV with `llvm-cov export -format=lcov` over every binary of that crate. Each record counts only the lines under that crate's own `src/`. [Decision](../decisions/D01M96Z5JVK381Y9S8H89TM7NRJ.md)

| Crate | `cargo test` arguments | Lines | Uncovered |
|---|---|---|---|
| `seikika-secrets` | `--lib --no-default-features` | 100% | 0 |
| `seikika-expr` | `--tests` | 90% | 78 |
| `seikika-model` | `--tests` | 84% | 1145 |
| `seikika-derive` | `--tests` | 57% | 960 |
| `seikika-connect-core` | `--tests` | 94% | 250 |
| `seikika-org` | `--tests` | 89% | 252 |

The first run, from an empty `target/coverage`, took 4 min 5 s and left 3.4 GB there. A second run with that target took 88 s, most of it the instrumented tests. A third ran with `CI=true` and `SEIKIKA_OPENFGA_BIN=/nonexistent`. All three wrote byte-identical NDJSON, so the uncovered counts the ratchet compares did not depend on those runs.

`seikika-derive` is at 57% on its own tests. A review that instrumented every workspace test put it above 90%, because the `seikika-org` and CLI tests run most of the pipeline. Here a line counts for the crate that owns it only when that crate's tests run it.

`seikika-api` and `seikika-cli` were not measured. `crates/seikika-api/tests/authz.rs` skips without an `openfga` binary and `crates/seikika-cli/tests/serve.rs` skips as root, so a laptop and CI's portal job, which installs OpenFGA, would count different lines. Building them instrumented would also add several GB to `target/coverage` on a shared disk.

`scripts/self-report.sh --skip runner,github-actions --baseline .seikika/results.json` then reported no regressions and five new entities at bronze (`newEntitiesAtLeast: bronze` holds), and nothing else stale. In a worktree nested inside another checkout, the task-runner connector failed until `MISE_CEILING_PATHS` stopped mise at the worktree: `mise tasks ls` also read the outer checkout's untrusted `mise.toml`. With `raise-line-coverage` restarted on 2026-12-07, `--update` recorded the five crates and the campaign's new start (9 in scope, 7 short, 2700 uncovered lines), keeping the 2026-12-02 start as `restartedFrom`.

After merging main with #462 (the `cel.null-compare` warning), the same command reported `seikika-expr` at 91% with 81 uncovered (new lines in `crates/seikika-expr/src/analysis.rs`) and `seikika-model` at 84% with 1146. The other four records did not change. The ratchet listed those two counts as its only regressions. `--update --accept maintainer-rust-coverage --keep-campaigns` recorded them and kept the campaign's 2026-12-07 start.
