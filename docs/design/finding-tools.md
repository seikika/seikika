# Finding the Tools a Repository Already Uses

*Status: removed after deprecation. Use `seikika tools overview` for checkout
inventory and `seikika tools coverage runs` for execution evidence.*
[Removal decision](../decisions/D01M9KWWKTH36FJNF9AENB75S6D.md)

## 1. Maintained interfaces

The inventory lists Git revisions, languages and package or workspace units.
Execution consumers use revision-bound receipts containing normalized per-file
outcomes. Runner and configuration details belong to their producers.

## 2. Original trial on four repositories

| Repository | Tools found (status) | Scripts CI runs | Time (release build) |
|---|---|---|---|
| This one (S4S) | ruff, zizmor, actionlint, clippy (in box); rustfmt, yamark, codeql (candidates) | 10 | 0.4 s (debug) |
| PostHog fork | 13: ruff, actionlint, semgrep, golangci-lint, eslint, clippy, rustfmt, shellcheck, hadolint, markdownlint, mypy, prettier, codeql | 15 | 0.12 s |
| Codex fork | 7: ruff, eslint, clippy, rustfmt, markdownlint, prettier, cargo-deny | 13 | 0.23 s (debug) |
| gh-aw fork | 8: zizmor, actionlint, semgrep, golangci-lint, shellcheck, markdownlint, prettier, codeql | 16 | 1.06 s, over 25 MB of workflow YAML |

**This repository, checked as the skill says:**
- **rustfmt and yamark:** formatters that CI gates pass or fail.
- **codeql:** already checked by `maintainer-supply-chain`.
- **The ten scripts:** gates and utilities (acceptance, parity, scale, release, ids), not
  per-file checks.

So nothing new enters this box. That is the expected result for a repository whose box was
built by hand: the inventory agrees with it.

**Noise found and fixed in the first runs:**
- Comment lines counted as commands.
- Python scripts under `scripts/` mentioned tools in code, e.g. `take-it-out.py`'s
  `if via == "semgrep"`. Only shell scripts there are now read as commands.
- gh-aw's agentic workflows are Markdown in `.github/workflows/`, and their prose counted. Only
  YAML workflows are read.
- One regex pass per tool over gh-aw's workflows took 20 s in a debug build. A `RegexSet` reads
  each line once.

## Sources

- [seikika-and-tools.md](./seikika-and-tools.md): slots, fittings and take-it-out
- [tool-installation.md](./tool-installation.md): installer IDs in portal pins
- The A/B forks of PostHog, Codex and gh-aw ([experiments/standards-ab](../../experiments/standards-ab))
