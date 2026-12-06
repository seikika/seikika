---
date: 2026-11-20
commit: ae380934b0
---

# Agent skill standards

**Context:** D72

`workspace` emits one `skill` record per `SKILL.md` (spec frontmatter checks, trigger words on word boundaries, body size as characters/4, eval cases in `evals/evals.json`, hidden Unicode, high-precision secret shapes). `maintainer-skill` on the four operator skills: all bronze (no fenced example; `add-scorecard` also names no limit; none have eval cases). `add-permission`'s description now says *when*. Fixtures: focused at gold, partial at bronze, unsafe at none. New rules and the new scorecard are meta gold. `seikika test portal` 43/43. Workspace conformance 15/15 (skill resync: 4 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: SkillSpector, SkillEvaluator, or a paired with/without-skill trial
