---
date: 2026-11-20
pr: 4
commit: 066fa1a636
---

# CLI skills

**Context:** D94

One `SKILL.md` per leaf command under `plugins/seikika-operator/skills/<slug>/`, named with the invocation (`seikika assess brief`, `seikika connector test`, `seikika describe portal`). `cli-skill` bronze is a `SKILL.md` path in the command's `documentedIn`. Fixtures: `validate` passes, `push` fails and the evidence names `seikika push`. `maintainer-skill` scores the new files silver. `skills-ref` 0.1.1 (`python3 -m skills_ref.cli validate`) accepts every skill in the plugin, including the four that were already there. `seikika test portal` 98/98. Ratchet `--update` then `--ci` matches; no regressions. Not a harness load

**Notes:** A command help string is not loaded until the agent already knows the command
