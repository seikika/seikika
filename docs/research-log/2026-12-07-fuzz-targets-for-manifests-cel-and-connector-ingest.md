---
date: 2026-12-07
---

# Fuzz targets for manifests, CEL and connector ingest

**The three cargo-fuzz targets in `fuzz/` ran locally with AddressSanitizer and found no crash, leak or timeout.** Until this change `.clusterfuzzlite/build.sh` compiled a C++ `LLVMFuzzerTestOneInput` that returned 0, and no workflow ran it, yet OpenSSF Scorecard's Fuzzing check gave 10/10 because the directory existed (issue #481).

Each target was run with `cargo +nightly fuzz run -O TARGET CORPUS SEEDS -- -max_total_time=N -rss_limit_mb=2560 -timeout=25` on Linux x86-64 (4 CPUs, shared with other builds), with rustc 1.102.0-nightly (d25cb0721 2026-12-06, the `nightly-2026-12-07` toolchain) and cargo-fuzz 0.13.2:

| Target | Input | Seeds | Time | Runs | Runs/s | Edges covered | Peak RSS | Findings |
|---|---|---|---|---:|---:|---:|---:|---|
| `manifest` | YAML through `serde_norway`, then `seikika_model::validate_manifest` | the 11 `examples/*/seikika.yaml` | 60 s | 47,188 | 773 | 19,637 | 560 MB | none |
| `ingest` | `seikika_connect_core::check::parse_batch`, then `partition` | the 30 `.ndjson` files under `examples/` and the connect-core fixtures | 60 s | 118,858 | 1,948 | 11,517 | 592 MB | none |
| `cel` | `seikika_expr::check` at three sites, `analysis`, `Expr::compile` and `eval` | 12 hand-written expressions in `fuzz/seeds/cel` | 60 s, then 300 s | 9,936, then 24,713 | 162, then 82 | 11,071 | 1,116 MB | none |

`cel` is the slow one: every call to `check` compiles the expression again, so the target checks one site per branch of `check` (a variable list, any identifier, extra functions) instead of all eleven, which took it from 96 to 162 runs per second. Its resident memory grew steadily over the 300 s run without a leak report; a long batch run would show whether it levels off under the 2,560 MB limit.

`parse_batch` moved from a private function in `seikika-api`'s ingest route to `seikika-connect-core`, so the fuzzer runs the code the server runs, without building the API crate. Its unit test covers an array, NDJSON with blank lines, an empty body and the line number in an error.

`.clusterfuzzlite/build.sh` was run outside Docker with `SRC` and `OUT` pointing at a scratch directory and `RUSTUP_TOOLCHAIN=nightly`: it wrote the three binaries and a seed corpus zip for each (12, 30 and 11 files). The pinned `base-builder-rust` image sets `RUSTUP_TOOLCHAIN=nightly-2025-09-05` (read from its image config on gcr.io), older than the workspace's `rust-version` of 1.97, so the Dockerfile installs `nightly-2026-12-07`. The Docker build itself was not run here (no Docker daemon); the pull request's `fuzz` workflow is its first run.

Sources: [ClusterFuzzLite Rust integration](https://github.com/google/clusterfuzzlite/blob/main/docs/build-integration/rust_lang.md) · [ClusterFuzzLite on GitHub Actions](https://github.com/google/clusterfuzzlite/blob/main/docs/running-clusterfuzzlite/github_actions.md) · [base-builder-rust Dockerfile](https://github.com/google/oss-fuzz/blob/master/infra/base-images/base-builder-rust/Dockerfile)
