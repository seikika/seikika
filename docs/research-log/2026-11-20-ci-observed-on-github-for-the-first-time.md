---
date: 2026-11-20
commit: 807ff7acd7
---

# CI observed on GitHub for the first time

**Context:** runs 7–10, `ubuntu-latest`

`ui`, `typescript-builder` and `reference-portal` pass. **`rust` failed at M2 acceptance in every run:** the image has no `/usr/lib/postgresql/16/bin/initdb`, so M2–M4 acceptance and every later step (the reference-portal comparison, Seikika for Seikika) never ran in CI. Fix: CI installs PostgreSQL 16 from the PGDG apt repository, and the scripts fail early with a hint. **`scale-budget` fails:** 2 threads, best of 3 full recomputes 24.4 s against the 10 s budget (7.3–8.4 s on the 4-vCPU dev container). Not changed: whether the budget is per hardware class, on a larger runner or at a smaller CI scale is a decision (v1-spec §10.4)
