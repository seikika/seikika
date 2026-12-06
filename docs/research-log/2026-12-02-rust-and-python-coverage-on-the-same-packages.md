---
date: 2026-12-02
pr: 311
commit: 9934aa7e22
---

# Rust and Python coverage on the same packages

On Linux with Rust 1.97.0, the `llvm-tools` component supplies `llvm-cov` and `llvm-profdata` next to rustc. `python3 scripts/rust_coverage.py` runs `cargo test --locked -p seikika-secrets --lib --no-default-features` with `-C instrument-coverage`, then `llvm-cov export -format=lcov`, and sums that onto the `seikika-secrets` crate. That job does not enable the remote secret backends. The crate was at 68% lines with 166 uncovered. coverage.py 7.18.0 (`Coverage.py, version 7.18.0 with C extension`) measures `packages/infrastructure/tests/test_collector.py` and sums that onto the infrastructure standards package, which was at 83% lines with 14 uncovered (`packages/infrastructure/collect.py` lines 25, 32, 55, 73, 103, 112, 144-147, 150-151, 157, 161). Pages CI installs that pin with pipx, so the fitting calls the `coverage` console script. JavaScript stays on `PackageJson` (`maintainer-js-coverage`). `raise-line-coverage` is the aggregate of the Rust, Python and JavaScript package cards. The JavaScript-only campaign is not kept beside it. Shell CI still runs bats, shellcheck and shfmt, not kcov or bashcov.

Before the padding fix, `cargo test -p seikika-secrets --lib rejects_padding_that_is_not_a_valid_suffix` failed: `decode("T===")` returned `Ok`. After rejecting `=` that is not a suffix of one or two padding characters, the same test passed. Before the collector fix, `CollectorTest.test_observed_at_without_a_timezone_is_rejected` failed with `TypeError: can't subtract offset-naive and offset-aware datetimes` on `observedAt` `2026-01-01T00:00:00`. After raising `ValueError`, the test passed. `python3 scripts/test_line_coverage.py` then failed with `TypeError: coverage_records() got an unexpected keyword argument 'package'` until the parser summed files onto one package. [Decision](../decisions/D01M8T6JWZXH1X82H31Q5XWYMHC.md)
