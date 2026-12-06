---
date: 2026-11-22
commit: 1f25fd5fbc
---

# Security A/B: a home-built scorecard against OpenSSF Scorecard

**Context:** `experiments/security-ab`

Fresh agents on OpenFGA (R1) and Codex (R2), with no network, against Scorecard 5.7.0 `--local`. Builds: A1 on R1, 161k tokens, 11 checks; A3 on R2, 163k tokens, 16 checks. A2 reused A1's on R2 for 162k tokens, as much as a build: it ran unchanged, but its secrets score (4.4) came from 20 Rust test fixtures, and it took 12 fixes (+161/−34 lines). In the areas both checked, Scorecard was wrong on 4 of 13 verdicts and the builds on none (one partly right). Each wrong verdict comes from a definition that stops at the presence of a tool or pattern: an agent prompt fed from issues, a Dependabot config whose entries update nothing, a write scope warned about but not deducted. The builds found 6 and 7 confirmed problems beyond Scorecard, among them a prompt injection, a nested workflow that never runs, and servers without `ReadHeaderTimeout`. They missed Fuzzing and unpinned `pip install`. Their areas converged (Jaccard 0.76), their scores didn't (up to 4.4 points apart per area). H1 and H5 fail; H2, H3 and H4 hold
