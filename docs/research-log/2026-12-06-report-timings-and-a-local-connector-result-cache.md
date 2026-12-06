---
date: 2026-12-06
---

# Report timings and a local connector result cache

**With `--cache`, a repeat `seikika report` on this repository's own portal takes 1.9 s instead
of 24 s and gives the same verdict. An edit to any tracked file makes it run every connector
again.** See D01M94KN8R42HC18AW9MQAXDDP3.

Command: `target/debug/seikika report .seikika --skip runner,github-actions --baseline
.seikika/results.json --ci --cache --timings`, run on a debug build in a cloud container, with the
ruff 0.14.0, zizmor 1.32.0 and actionlint 1.7.12 pins, and an empty `SEIKIKA_REPORT_CACHE_DIR`.

| Run | `workspace` connector | Scoring | Whole report |
|---|---|---|---|
| Cold (empty cache) | 22.2 s | 0.9 s | 24.0 s |
| Warm (same checkout) | 0.0 s (cached) | 1.0 s | 1.9 s |
| After appending a comment to a tracked `.rs` file | 22.3 s | — | 24.2 s |

On a cold run, `--timings` showed the other connectors running at the same time as `workspace`:
`surfaces` 5.5 s, `seikika` 4.9 s, `maintainer-shell` 4.3 s and `js-coverage` 3.8 s. `workspace`
alone sets the wall time.

Both runs, without `--cache` and warm with it, printed `baseline: no regressions` and
`coverage maintainer-python: complete (83/83 expected subjects evaluated)`, and both exited 0.

The unit tests in `crates/seikika-cli/src/report/cache.rs` check the key against a scratch
repository:
- an ignored file leaves the key unchanged;
- an edit to a tracked file changes it;
- an untracked file changes it, by name and by content, including a file outside the
  subdirectory the report runs from;
- the key is the same from any directory of the checkout.
