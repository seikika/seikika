---
date: 2026-11-20
commit: 0d040156de
---

# M0: `seikika validate`

**Context:** Rust workspace; jsonschema 0.61, cel 0.16, serde_norway 0.9 as the maintained fork of the deprecated serde_yaml

Reference portal: 0 errors (manifest + 29 fixture messages), 10 ms release / 63 ms debug. `scripts/validate-parity.py`: 25 checks, 0 mismatches; the 15 cases `tools/validate.py` rejects are rejected with the expected codes, and 9 more are caught by Rust-only checks (CEL syntax and variables per site, duplicate names, relation targets, authority fields, connector record keys, fixture record kinds, missing files). `cargo test`: 10 tests pass, and the negative-case test fails when an expectation is wrong. `cargo clippy -D warnings` clean
