---
date: 2026-11-21
commit: be8c5adda7
---

# Standards lifecycle A/B (R3, round 2)

**Context:** `experiments/standards-ab`

Fresh general-purpose agents on the same model, 40 tool calls per phase, no network. Arm A: bespoke scripts; arm B: Seikika. Standards from the forks' `AGENTS.md`: S1 PostHog's person-table ORM rule (a regex with exemptions), S2 Codex's 800-line Rust modules, S3 the same reused on OpenFGA's Go. Phases: write, a scripted gate (18 cases), change (add two models, exempt a file, 800 to 700 lines), reuse, read (five questions). Scored by an independent count (`harness/truth.py`). **Both arms exact in every phase and gate case. Seikika: 582k tokens, 125 calls, 2,455 s; bespoke: 445k, 57, 590 s**, and Seikika cost more in every phase. Reuse was copy-and-edit in both arms. Arm B's 18 friction items: no numeric ratchet, `jq` over internal JSON, no campaign JSON or freeze, no way to accept an intended change, no parameterised package, missing connector reference and starter, two bugs, 40 s PostHog runs. Both arms missed that PostHog already enforces S1 with semgrep (`--error`), with `nosemgrep` on 65 of 80 occurrences. The S3 truth was corrected from 11 to 15 files (it had copied Codex's `tests/` exclusion) before either arm was scored on it. Limits: one run per phase and arm; textual standards only
