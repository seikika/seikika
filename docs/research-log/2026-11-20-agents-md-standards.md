---
date: 2026-11-20
commit: 7b4c74bd21
---

# AGENTS.md standards

**Context:** D75

`workspace` emits one `agent-doc` record per `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` (canonical filename, relative links, command lines, line count, a `decisions.md` mention, hidden characters, high-precision secret shapes). `maintainer-agent-doc`: `AGENTS.md` and `CLAUDE.md` both gold (134 lines with `cargo test` and a decision-log link; the alias is five lines that point at `AGENTS.md`). The new design doc lands at silver. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 52/52. Workspace conformance 18/18 (agent-doc resync: 2 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: an LLM reading of the prose
