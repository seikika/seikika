---
date: 2026-11-20
commit: 1902d33633
---

# Example standards

**Context:** D78

`workspace` emits one `example` record per README under `examples/` and `experiments/` and per file in `docs/examples` (heading, relative links, command lines, a design or decision citation). `maintainer-example`: 9 gold. `examples/reference-portal/executors/github-apps/README.md` is bronze: links resolve and it cites D40, and it names no command that checks the executor. `expected/` was not regenerated. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 61/61. Workspace conformance 21/21 (example resync: 10 records). Ratchet `--update` then `--ci` matches; no regressions
