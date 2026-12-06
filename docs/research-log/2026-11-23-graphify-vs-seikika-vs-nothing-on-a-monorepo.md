---
date: 2026-11-23
commit: 0dcdaaec0a
---

# Graphify vs Seikika vs nothing on a monorepo

**Context:** `experiments/graphify-monorepo-ab`, protocol 2

Codex via the fork `loganvolkers/codex` at `859dbe27` (120 crates, 948,570 lines), exported with `git archive`. Graphify 0.9.118 code-only build with its Cargo pass, no LLM: 59 s, 63,888 nodes, 181,569 edges (597 `depends_on`). Seikika repo portal over the Cargo workspace, served per run from the debug build at `9bac4f3`. Two dry runs saturated the score (arm A 0.994 after one hardening), so it became a guard before round 1 (L21); the second dry run found a Q3 gold item the gold had missed (19 to 20). Round 1: 15 fresh local subagents, all answered, none read outside its workspace (an adjudicator transcript scan for relative escapes found none). One fresh agent graded blind; the gold sha256 matched. M1–M9, M12 and M13 inconclusive, M10 and M11 hold; D01M84ZW6K2V9CV2SD644DE5M0S stands. Re-checked by hand: `graphify query "which crates depend on codex-tools"` returns no package node, while `graphify explain codex-tools --all` lists the 7 direct dependents; `explain read_thread` is ambiguous across 6 nodes; `path handle_output_item_done spawn_pty_process` finds no directed path. Fix: `seikika graph --relation dependsOn --direction in --depth 3` returns all 29 dependents of `codex-tools` in one call on a frozen arm C workspace; three CLI unit tests; `skills-ref validate` on `graph`. Write-up: [ADJUDICATION.md](../../experiments/graphify-monorepo-ab/ADJUDICATION.md)
