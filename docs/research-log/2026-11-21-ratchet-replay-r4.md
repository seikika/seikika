---
date: 2026-11-21
commit: 8d2eb5ab57
---

# Ratchet replay (R4)

**Context:** `experiments/out-of-box/replay.sh`

Each fork's last first-parent commits, oldest first, through `seikika report --baseline` against the previous commit's results, as CI would have run them; the baseline is then rebuilt, since upstream merged every commit. OpenFGA 39 commits, Codex 39, gh-aw 39, PostHog 24: **141 commits, 133 pass, 3 regressed, 5 stale**. The regressions, checked against each commit's evidence: gh-aw `b5694a414` added `actions/github-script@v9` unpinned (zizmor high `unpinned-uses`, `pinned-to-sha`, `pinned-everywhere`), a real supply-chain regression; `f4404c3d5` made actionlint report `property "pre_activation" is not defined` in a generated workflow, probably a real reference to a job outside `needs`, not confirmed; `be710efe7` failed gold `zizmor-clean` on low `self-repository` notes only, noise. Stale (an improvement the baseline must record under `--ci`): OpenFGA `c0f5c1388` ("add concurrency-group to PR-related CI steps", 4 workflows) and 4 gh-aw commits, 3.5% of commits. Codex and PostHog: no flags in 63 commits. Results are in `experiments/out-of-box/replay-*.tsv`
