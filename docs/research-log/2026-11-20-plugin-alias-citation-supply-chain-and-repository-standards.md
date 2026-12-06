---
date: 2026-11-20
pr: 2
commit: 3b8725b36b
---

# Plugin, alias, citation, supply-chain and repository standards

**Context:** D81–D86

`workspace` emits one `plugin` record per `plugins/*/plugin.json` (1.0.0 schema, name, description, skill paths, `mcp.json`, a one-token stdio command, header secrets, `..` paths) and one `repo` record per checkout (Dependabot gaps, a `github/codeql-action` workflow, whether that action is pinned, a `SECURITY.md`, CODEOWNERS for `.github/workflows/ci.yml`). `agent-doc` also matches `.cursorrules`, Copilot instructions, and `.cursor/rules` and `.claude/rules`, and reports backtick check commands that do not appear in a workflow. `doc` reports cited decision ids that are not rows of `docs/decisions.md`. A second derive pass scores `maintainer-repo` from `cards`: the level is the lowest constituent in `policy.repoRollup`, with unknown rules and `/demo/` fixture ids excluded. `maintainer-plugin`: `plugins/seikika-operator` gold. `maintainer-agent-doc`: `AGENTS.md` and `CLAUDE.md` both gold. `maintainer-docs`: 61 silver, 8 skipped; the four new design docs are silver. `maintainer-supply-chain` and `maintainer-repo`: `repo:seikika/seikika` none (no Dependabot file, no code-scanning workflow, no `SECURITY.md`; the repository level follows that none). Those two files were not added in order to pass. New kinds, fields, rules and the three scorecards are meta gold. `seikika test portal` 89/89. Workspace conformance 24/24 (plugin resync: 1, repo resync: 1, doc resync: 69). Reference portal `expected/` was not regenerated. Ratchet `--update` then `--ci` matches; no regressions. Not run: loading the package in a second harness, code-scanning alert counts, `npm audit`
