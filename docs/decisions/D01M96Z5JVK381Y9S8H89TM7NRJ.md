---
id: D01M96Z5JVK381Y9S8H89TM7NRJ
decided: 2026-12-07T00:41:27Z
---

# Rust line coverage measures the core library crates

## Decision Outcome

**`scripts/rust_coverage.py` measures every crate in its `CRATES` table, each with its own `cargo test` arguments: `seikika-secrets`, `seikika-expr`, `seikika-model`, `seikika-derive`, `seikika-connect-core` and `seikika-org`. A crate's record counts only the lines under its own `src/`, as its own unit and integration tests run them. A crate is listed only when those tests need no Postgres, OpenFGA, network or tool on PATH. `seikika-api`, `seikika-cli` and `seikika-store` stay out.** This is the maintainer SDLC. It extends [D01M8T6JWZXH1X82H31Q5XWYMHC](D01M8T6JWZXH1X82H31Q5XWYMHC.md), which measured `seikika-secrets` alone. The scorecard, its levels and its floor are unchanged.

1. **The ratchet compares exact uncovered-line counts.** `lines-covered` stores `uncoveredLineCount` as its measure. A count that grows is a regression, and one that shrinks leaves the baseline stale until `--update`. A crate whose count depends on the machine would make the gate flaky. On 2026-12-07 three runs of the six jobs gave byte-identical records, one of them with `CI=true` and `SEIKIKA_OPENFGA_BIN=/nonexistent` set.
2. **`seikika-api` and `seikika-cli` would not count the same lines on a laptop and in CI.** `crates/seikika-api/tests/authz.rs` skips without an `openfga` binary, which CI's portal job installs. `crates/seikika-cli/tests/serve.rs` skips when run as root. CLI tests shell out to `git`, and `seikika tools` branches on what is on PATH. They are also the crates most pull requests change, so nearly every change would need an instrumented run to refresh the baseline. `seikika-store`'s Postgres tests are `#[ignore]` and run in the M2 acceptance script.
3. **Only a crate's own tests count for it.** Lines of `seikika-derive` that only `seikika-org` or the CLI tests reach are uncovered on `seikika-derive`. The fix names one place to add a test: the crate that owns the line. The workspace-wide figure is higher.
4. **New crates enter at bronze,** which the card's `newEntitiesAtLeast: bronze` floor accepts. `raise-line-coverage` restarted on 2026-12-07 with them in scope. Its 2026-12-02 starting point is kept as `restartedFrom`.

## More Information

**Status:** ✅

**Where:** [design/maintainer-sdlc.md](../design/maintainer-sdlc.md), [scripts/rust_coverage.py](../../scripts/rust_coverage.py), [.seikika/standards/coverage.yaml](../../.seikika/standards/coverage.yaml)
