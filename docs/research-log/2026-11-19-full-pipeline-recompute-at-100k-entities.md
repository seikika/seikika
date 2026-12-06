---
date: 2026-11-19
commit: 9a9a4bb987
---

# Full-pipeline recompute at 100k entities

**Checked:** Full-pipeline recompute at 100k entities / 2M relations / 10k users / 100 CEL rules (merge, rules, cross-entity aggregates, closures, roll-ups, tuples, permission view), [`experiments/derived-state-scale`](../../experiments/derived-state-scale)

Rust + cel-rust: 2.97 s on 4 threads (11.8 s on 1); ~98% of it is CEL. Postgres 16 materialised views: 2.61 s (+18.5 s to materialise ListObjects for all users). Identical outputs. Single-entity update 0.33–1.55 ms. Basis for [technology-critique.md](../technology-critique.md) §7.1
