---
date: 2026-11-23
commit: 44fe19b434
---

# DX Benchmarks: prior art

**Context:** D01M82X2K0DYWTCA23MQJ4CKR0Z

Searched and read for [design/dx-benchmarks.md](../design/dx-benchmarks.md) §5. Anthropic's "Demystifying evals for AI agents" (2026-01-09) was read in full: grade outcomes, not paths; capability against regression evals; pass@k against pass^k; read transcripts; isolate trials; start with 20–50 tasks from real failures. From search results and abstracts: METR's RCT (16 developers, 246 tasks, 19% slower, believed 20% faster); ABC (NeurIPS 2025; flaws in 7 of 10 benchmarks); BetterBench (46 criteria; most don't report significance); OpenAI dropping SWE-bench Verified (2026-02-23; at least 59.4% flawed tests in an audited subset), then retracting Pro; Terminal-Bench 2.0 and Harbor (89 verified tasks); HAL and "AI Agents That Matter" (cost-controlled evaluation); Next.js Evals (AGENTS.md 100% against skills 79%, corroborated by the Next.js 16.2 post); Convex's leaderboard (guidelines worth about 20%, Convex's figure); Netlify's AX; DevEx (ACM Queue 2023). TechEmpower's rules were read only through forks and round posts (secondary). We found no developer platform publishing pre-registered agent A/Bs of its own lifecycle against alternatives; that is a search result, not proof of absence
