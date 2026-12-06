---
date: 2026-11-19
commit: 9a9a4bb987
---

# Build cost of dbsp, wasmtime, tantivy and async-graphql

**Checked:** Build cost of dbsp 0.384, wasmtime 50.0.3, tantivy 0.27, async-graphql 7.2.1 vs axum/sqlx/rmcp/cel, [`experiments/build-cost`](../../experiments/build-cost)

**rustc 1.97.0 ICE compiling dbsp** at opt-level 2 (Feldera pins 1.99.0). On 1.99.0: clean dev build 496 s vs 96 s, release 363 s vs 64 s, 494 vs 167 crates, release binary 52.9 vs 10.1 MB; edit rebuilds 1.2–1.3 s vs 0.45–0.5 s
