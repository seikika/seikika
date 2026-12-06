---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# actions-ab round 0 and its friction fixes

**Context:** `experiments/actions-ab`

One fresh subagent ran the Seikika arm's dry run at `cf61bb0` on three pinned forks (dependabot-proxy, graphify, valtio, with local bare origins). C1 passed: `DEPRECATED.md` was on all three origins' `main`. It wrote 824 lines to maintain after striking 780 lines of run records, 425 of them a CLI over the REST API; 106 tool calls; 886 s (`results/r0/`). The four gaps behind those lines were closed and tested before round 1: a `change` with `land: push` (unit tests against a bare origin, one with a `pre-receive` hook that refuses and one with a `post-receive` hook that resets `main`, both ending `failed`); a change verified by its base without a postcondition; `seikika run --url` with `--approve`, `--runs` and `--wait`; served runs written through and reloaded (a unit test restarts a store and fails only runs whose executor it cut off). `scripts/m5-acceptance.sh` step 8 runs them end to end: a `land: push` change in a repo portal waits (exit 3) and pushes nothing; through the served org, bob's `--approve` lands `SECURITY.md` on gamma's origin `main`, the child verifies it `by: base`, and the run is listed again after the server is killed and restarted. `skills-ref validate` (agentskills) passes on the `run` and `serve` skills
