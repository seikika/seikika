---
date: 2026-11-20
commit: c7ca831b35
---

# M1: derived-state pipeline

**Context:** `crates/seikika-derive`

The five reference outputs are **byte-identical** to `tools/reference.py`'s (`cargo test -p seikika-derive`, and `seikika derive --out` + `cmp`); 20/20 hand-written expectations pass through `seikika test`; output is independent of arrival order; `seikika plan --local` reports field (with provenance), level, rule, tuple, option, action and MCP-tool changes. Scale (`cargo run --release -p seikika-derive --example scale`, 4 vCPU): 100k services, 1k teams, 10k users, 2M relations, 100 rules → **7.3–8.4 s** per full recompute (budget 10 s). The first version took 36 s: binding a CEL variable deep-converts maps and lists, so the pipeline now binds each entity once per stage and evaluates all its expressions in that scope, numbers entity ids for relation building, and passes `inbound` lists lazily
