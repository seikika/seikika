---
date: 2026-12-09
---

# Language resolution follow-ups E5 and E6

This entry records the two follow-ups to
[experiments E1 to E4](2026-12-09-language-resolution-experiments-e1-to-e4.md), run before
deciding on a full implementation of reserved `Language` and `Unit` kinds and language
profiles. Write-ups: [E5](../../experiments/language-resolution/rust-spike/README.md) and
[E6](../../experiments/language-resolution/codex/README.md). Nothing is decided.

## Question

- **E5.** Does a policy-only resolver with Linguist's rules compiled into a Rust binary answer
  within 300 ms p50 as a fresh release process? The Python prototype took about 540 ms.
- **E6.** Does the profile format fit a repository unlike Seikika's, written only from that
  repository's own files? The bars were registered and pushed (a29f113) before the profile was
  written.

## Verified

| Experiment | Result |
|---|---|
| E5 Rust spike | 3 rounds × 32 files, fresh process: 15.2 ms p50 / 16.8 ms p95 with ancestor-only unit discovery, 29.7 / 31.9 ms reading every manifest. Loading the registry takes 0.4 ms; spawning `git` is about half of what remains. Answers identical to the Python prototype on 32 of 32 files. Release binary 3.36 MB. |
| E6 B1 sources | 74 sources and checklists, all resolving to Codex files, headings or lines: pass. |
| E6 B2 coverage | 264 of 4,762 text files undecided (5.54 %, bar 5 %); `.rs`, `.ts`, `.bzl` and `BUILD.bazel` complete, `.py` 9 of 123 undecided: fail. |
| E6 B3 resolution | 32 of 32 get a language and units, stacked Bazel + Cargo included; 14 of 31 files not excluded have no check beyond the every-file tools: fail. |
| E6 B4 format | Eight additive keys (`registry` filenames, interpreters and overrides; `prefer`; `everyFile` and its `skip`; `exclude[].except`; `review.checklists`); no S4S field changes meaning; dialects don't compose: pass. |
| E6 B5 no portal | No `.seikika/results.json`: standing reported absent, no error: pass. |

## Not verified

- E5 ran in one cloud container; no second machine or cold file cache was tried.
- E5 ports only the profile keys S4S uses. E6's eight additions and a checkout with no
  baseline are not ported, so the Rust spike has not answered for Codex.
- E6's bar failures measure Codex's own CI as much as the format. No Codex maintainer was asked
  whether the undecided files should be governed or excluded.

## Friction

- Linguist's `vendored` flag covers `.github/` and `.vscode/`, so excluding by it hides files a
  portal maintains. E6's first run made that mistake.
- Linguist matches Starlark by exact file name, so `*.BUILD.bazel` files get no language.
- The pre-commit reviews found three misleading E6 results (codespell's skip list, a too-wide
  `third_party/**` exclusion, excluded Bazel files); all were fixed before commit.
