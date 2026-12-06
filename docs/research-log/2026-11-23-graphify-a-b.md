---
date: 2026-11-23
commit: da9a55d42d
---

# Graphify A/B

**Context:** `experiments/graphify-ab`, protocol 2

graphifyy 0.9.118 installed with `uv tool`; its source read at `Graphify-Labs/graphify` `013a646`. Graphs built over Seikika `a8f7e03` (10,927 nodes, 16,057 edges, 954 communities; 17 document subagents, 413 calls, 4.27M characters read) and loganvolkers/openfga `7d89a566` (6,429 nodes, 30,811 edges, 214 communities; 3 subagents). `graphify install --platform cursor` writes an always-applied rule making a `graphify` query mandatory before Read, Grep, Glob or Bash; tree-sitter's SQL grammar is not installed. A dry run found `graphify` missing from subagent shells' `PATH` (fixed by a `/usr/local/bin` symlink in both arms). Round 1: 20 fresh local subagents, every prompt checked byte-for-byte against `prompts/rendered/r1/`, none read outside its workspace, all answered. Two fresh agents graded blind; gold sha256s matched the pre-registration. K1–K6 inconclusive, K7 holds: coverage saturated (0.955 on OpenFGA and 1.000 on Seikika in every run). Outcome: not adopted (D01M84ZW6K2V9CV2SD644DE5M0S). Write-up: [ADJUDICATION.md](../../experiments/graphify-ab/ADJUDICATION.md)
