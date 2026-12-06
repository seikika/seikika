---
date: 2026-11-24
pr: 83
commit: c54bf3d754
---

# Graphify red team

**Context:** `docs/graphify-red-team.md`

A fresh background subagent with none of the designer's context, given only artifact paths and told to steelman Graphify, reviewed both Graphify benchmarks, the survey and the decision. Re-checked by the designer: exact two-sided Mann-Whitney by full permutation over both `r1.tsv` files (Seikika calls and read p = 0.0079 each; OpenFGA wall time 0.016; Codex p ≥ 0.22); a 20,000-trial simulation of the *W* rule at five runs per arm (detects 0.4%, 4%, 23%, 58% at 0, 1, 2, 3 SD; the rank test 3.5%, 20.5%, 68%, 95%); `graphifyCommands` across 35 Graphify runs (`affected` 0); 973 Markdown changes in 141 of the 200 commits before `a8f7e03`; the same post-hoc test across the four protocol-2 benchmarks (10 of 39 comparisons separate, in both directions). DX's newsletter confirms CAFE(S) "provides a definition of context quality, not a measurement system"; ACM Queue returned HTTP 403 to scripted access. The six independent studies' pages returned HTTP 200; their figures are the red team's reading. Triaged in `docs/graphify-red-team-response.md`; D01M85G2YXV2VRTZWQJ33MHXCKN, D01M85G2ZXXPQRXWKQF7TWV2RTP, L23, Q21
