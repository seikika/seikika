---
date: 2026-12-26
---

# Operations rehearsal and dependency terms

This is top-down work, on the central portal, and about the box.

**Result.** The operations rehearsal went from 1 to 11 of 11 checks on commit 1f24f1e0. The numbers,
the machine and the limits are in
[experiments/operations/RESULTS.md](../../experiments/operations/RESULTS.md).

**What ran.** `experiments/operations/rehearse.py` with the released 0.19.0 as the previous build,
and `upgrade_policy.py` on databases written by the released 0.17.0 and 0.19.0. Postgres 16 and
OpenFGA 1.22.1 were real. Load on three instances behind HAProxy ran on the same four CPUs.

**What changed in the method.** `two_instances` was added after a load test found its fault, so its
bar was not set in advance. The rollback step of `upgrade` now waits until the old release serves
the catalog. Its bar did not change.

**The 0.19 policy digest.** A test in `crates/seikika-model/tests/reserved.rs` compares the kinds
this build derives for 0.19 with a sha256 taken from the source of the released tag `v0.19.0`.

**Terms of new direct dependencies.** All are linked unchanged into the MIT-licensed binary, and
each license allows that with its notice kept. The license fields come from the crates'
`Cargo.toml` files.

| Crate | License | Use |
|---|---|---|
| `tower-http` | MIT | A limit on how long a request body may pause |
| `hyper`, `hyper-util` | MIT | Serving connections, already present through `axum` |
| `regex` | MIT or Apache-2.0 | Patterns in list filters, already present through `cel` |
