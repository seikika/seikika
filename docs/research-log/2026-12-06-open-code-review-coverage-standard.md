---
date: 2026-12-06
---

# Open Code Review coverage standard

**Before this change, Open Code Review (OCR) skipped 95 test files in Seikika and reviewed Rust
only against its built-in checklist.** OCR's default exclusions skipped 67 Rust, 19 Python and
9 TypeScript test files. It reviewed 222 Vue files against its generic checklist. After this
change OCR reviews every test file. Each of the 346 Rust files gets OCR's Rust checklist with
Seikika's crate standards added. These findings support decision
[D01M966B03WA8JCCJAVN84VF4HD](../decisions/D01M966B03WA8JCCJAVN84VF4HD.md). The OCR internals
are described in [the earlier entry](2026-12-06-open-code-review-rules-and-prompts.md).

## Method

- Ran OCR 1.14.9 (`ocr --version`: commit `90457245`) on this checkout at the merge base with
  `main` (`3b972a5e`), with `HOME` set to an empty directory.
- `ocr scan --preview --format json` lists every tracked file with `will_review` and
  `exclude_reason`. It took about 3 s for 5,525 files.
- `ocr delegate rule --format json --commit HEAD -- PATHS` returns the winning rule group for
  any paths, including files outside the diff. Each group has `source` (`system` or `project`)
  and `pattern`. A merged rule's text starts with "## System-Specific Rules". It took about 0.7 s
  for 5,525 paths.
- The same lookup in an empty repository with one empty commit gives OCR's built-in rule for
  each path.
- The release binary `opencodereview-linux-amd64` from the v1.14.9 GitHub release matches the
  digest in the release's `sha256sum.txt`
  (`0aa015188399050504beb5dff362f4ca1932e1a5fc3a035a98c8076a55130617`) and reports the same
  commit as the npm package.
- `packages/open-code-review/review-coverage.py` combines these. A full run on this checkout
  took 4.9 s and printed 5,537 records.

## What OCR does that a configuration must account for

| Observation | Consequence for the standard |
|---|---|
| `delegate rule` also answers for files `scan` excludes | A rule's `wins` counts only files OCR reviews |
| `include` in `rule.json` overrides both `default_path` and `unsupported_ext` exclusions | Test globs and `**/*.jq`, `**/*.pp`, `**/*.tpl` and `**/*.Dockerfile` make those files reviewable |
| Included files with no matching rule get the generic checklist (`pattern: default`) | `language-checklist` fails until a rule covers them |
| OCR's default exclusions include `**/tests/**/*.rs`, `**/tests.rs`, `**/*_tests.rs`, `**/test_*.py`, `**/*.test.{ts,mts,…}` and `**/fixtures/**` (`internal/config/allowlist/default_exclude_patterns.json`) | The fitting treats files under `fixtures`, `testdata` and `golden` as data rather than tests |
| OCR has no built-in rule for Vue, CSS, TOML outside Cargo, Dockerfiles or shell | These stay on the generic checklist until the project has standards to compile |

## Coverage of this checkout

| Language | Before | After |
|---|---|---|
| Rust | 67 test files skipped; OCR's checklist only | All reviewed; merged project checklist (standardized) |
| Shell | Compiled project checklist | Unchanged (standardized) |
| Python, TypeScript | 19 and 9 test files skipped | All reviewed; OCR's checklist (checklisted) |
| Vue, CSS, TOML, Dockerfile | Generic checklist | Unchanged (reviewed) |
| jq, Puppet, Helm templates | Not reviewed (`unsupported_ext`) | Generic checklist (reviewed) |
| SVG | Counted by tokei as code | Skipped: image assets |

## Practices from the literature

A research agent surveyed vendor documentation and papers on AI code review. The papers below
were read from search snippets and abstracts only, because arxiv.org is blocked in this
environment. They are secondary.

| Source | Claim used |
|---|---|
| arXiv:2412.18531 | An industrial LLM reviewer grounded in project context resolved 73.8% of its comments |
| arXiv:2501.15134 (BitsAI-CR) | A taxonomy of review rules plus a filtering pass raised precision; outdated-comment rate was tracked |
| arXiv:2502.06633 | Combining static analysis with LLM review improves results over either alone |
| arXiv:2508.18771 | AI review comments were addressed in 0.9–19.2% of cases against about 60% for human comments |
| GitHub Copilot and CodeRabbit path instructions | Path-scoped instructions, with each glob checked against files |

docs.coderabbit.ai, docs.github.com and open-codereview.ai were also blocked. The OCR claims in
this entry come from its source and from running the CLI.

## Limits

- The fitting finds tests by directory and file name, not by reading the code.
- `defersToTools` looks for "do not comment" and similar phrases. The rubric judges whether the
  list is right.
- Review outcomes (precision, severity, comments acted on) are not measured; OCR does not record
  them.
