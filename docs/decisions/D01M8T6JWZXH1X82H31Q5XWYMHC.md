---
id: D01M8T6JWZXH1X82H31Q5XWYMHC
decided: 2026-12-02T01:40:55Z
---

# Line coverage is scored on the package

## Decision Outcome

**Line coverage is a fact about the package, and one campaign adds those packages up.** This is the maintainer SDLC. There is no coverage kind. `llvm-cov` writes the count onto the `Crate` (`seikika-secrets`, `maintainer-rust-coverage`). coverage.py 7.18.0 writes it onto the `StandardPackage` (`infrastructure`, `maintainer-py-coverage`). `node --test` writes it onto the `PackageJson` that owns the file (`maintainer-js-coverage`, D01M8T71FV7XFSARYGJJPGX4AHK). Bronze means the tool reported a line percent for that package. Silver means every counted line in the package ran. `raise-line-coverage` is the aggregate across those packages. It replaces `raise-js-line-coverage`: JavaScript stays on that package card, and the JavaScript-only campaign is not kept beside the aggregate. A package with no coverage record is outside its card.

The Rust job is `cargo test --locked -p seikika-secrets --lib --no-default-features` with `-C instrument-coverage`. `llvm-cov` is the `llvm-tools` component in `rust-toolchain.toml` (Rust 1.97.0). It is not a second coverage crate. Remote secret backends stay out of that binary. The Python job is coverage.py on `packages/infrastructure/tests/test_collector.py`. The JavaScript job is the `node --test` suites CI already runs that do not need the seikika binary. `scripts/rust_coverage.py`, `scripts/py_coverage.py` and `scripts/js-coverage.mjs` only sum LCOV onto the package. Each tool still reports on its own, with the same command and the same counts.

## Confirmation

On 2026-12-02, before the padding fix, `decode("T===")` returned `Ok`. `rejects_padding_that_is_not_a_valid_suffix` failed. The same day `test_observed_at_without_a_timezone_is_rejected` failed: a receipt `observedAt` of `2026-01-01T00:00:00` raised `TypeError` from subtracting a naive datetime from an aware one. `scripts/test_line_coverage.py` failed first with `TypeError: coverage_records() got an unexpected keyword argument 'package'`, and `scripts/js-coverage.test.mjs` failed first because `scripts/js-coverage.mjs` was not there.

## Decision Drivers

Shell is not on this campaign. CI runs bats, shellcheck and shfmt. None of those reports line coverage.

## More Information

**Status:** ✅

**Where:** [design/seikika-for-seikika.md](../design/seikika-for-seikika.md), [design/thresholds.md](../design/thresholds.md), [design/maintainer-sdlc.md](../design/maintainer-sdlc.md)
