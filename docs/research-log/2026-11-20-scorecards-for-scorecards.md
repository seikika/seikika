---
date: 2026-11-20
commit: 1c1c120dbc
---

# Scorecards for scorecards

**Context:** D71

`seikika describe scorecards` over this portal, the starter and the reference portal: 83 records (68 rules, 15 scorecards). First meta run: rules 32 gold, 1 silver, 9 bronze, 26 none (untested 26, never both outcomes on fixtures 18, no evidence 17, non-trivial without evidence 13); scorecards 3 gold, 9 silver, 2 bronze, 1 none (11 with an untested rule). CEL analysis: `validate` now rejects `join`/`flatten` (`cel.function`); probing showed member functions (`startsWith`) only resolve when called on a value, so the declared-function probe tries both forms. Introducing `newEntitiesAtLeast` without a bootstrap rule reported 27 meta entities as regressions; a scorecard new to the baseline now baselines first. The ratchet caught this change twice (`compare` 90 lines and complexity 16; the CEL walker complexity 17); both split, baseline unchanged. `--update` twice is stable and `--ci` matches. Disk filled during the build (Go module cache from the linter installs, research clones); cleared
