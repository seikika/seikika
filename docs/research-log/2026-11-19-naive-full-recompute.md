---
date: 2026-11-19
commit: 78a20206d8
---

# Naive full recompute

**Checked:** Naive full recompute, 100 CEL rules × 100k entities (cel-rust 0.16 at `004a4b8`, 4 vCPU), [`experiments/full-recompute`](../../experiments/full-recompute)

6.3–7.1 s single-threaded, 1.75–2.0 s on 4 threads; team closure + roll-up 5–7 ms. Basis for [adversarial-critique.md](../adversarial-critique.md) §7 (H4)
