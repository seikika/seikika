---
date: 2026-11-23
pr: 53
commit: 3f9641b159
---

# Connector learning-tax fixes

**Context:** D01M83FFM2K6XS4EAVHVP92TBDZ, after connector-ab C1/C2 fail

`examples/connector-scaffold`: `cargo build`; `seikika connector test` 10/10 PASS; `seikika connector drive --kinds example-item --config '{"seed":"alpha"}'` prints one record NDJSON, exit 0. `skills-ref validate` on `author-connector` and `connector-drive`. `Source::version()` required; first-party connectors override with crate `CARGO_PKG_VERSION`.
