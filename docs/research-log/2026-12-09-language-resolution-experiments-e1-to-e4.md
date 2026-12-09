---
date: 2026-12-09
---

# Language resolution experiments E1 to E4

This entry records experiments E1 to E4 of the concepts document *Native language support in
Seikika* ([claude.ai artifact](https://claude.ai/artifact/N8fLnKsBam3y8UTKmTSw4n)). Method, pins,
tables and reproduction are in
[experiments/language-resolution](../../experiments/language-resolution/README.md). Nothing is
decided yet. A decision would extend
[D01M92F2SKX621PH8DS7DBGBWTM](../decisions/D01M92F2SKX621PH8DS7DBGBWTM.md) and
[D01M966B03WA8JCCJAVN84VF4HD](../decisions/D01M966B03WA8JCCJAVN84VF4HD.md) and update
[reserved-kinds.md](../design/reserved-kinds.md) §2.1.

## Question

Can preflight answer "what governs this path" from policy alone, through a language registry,
ecosystem units and per-portal language profiles, and does that work on portals unlike ours?

## Verified

| Experiment | Result |
|---|---|
| E1: Linguist-order classifier vs GitHub and tokei | On Seikika `main` (3ea406e), 17 of GitHub's 18 languages, every byte share within 0.07 pp; `jq` (2 ambiguous files) missing. tokei agreement on files both classify 99.6 %, 96.4 %, 99.9 % and 98.4 % on Seikika, Codex, gh-aw and PostHog forks; 0.23–0.63 ms per file. |
| E2: ecosystem unit discovery | Every hand-listed S4S unit found, 37/37 crates and 14/15 `package-json` entities attached. Codex stacks Bazel and Cargo in 121 directories. Discovery 21–101 ms. |
| E3: S4S profiles from ten sources | `.rs` covered; 37 of 56 in-scope file types complete; 129 files (3.4 %) in 19 types undecided; 339 files rest on unsigned exclusion proposals. |
| E4: resolution-only preflight, 32-file sample | 31 of 32 name a standard beyond the two repository-wide scorecards (today's preflight names any standard for 18); warm p50 3.1 ms; cold Python CLI 539 ms, 523 of it loading the context, about 350 of that Linguist's YAML. 8 files lose a filename-specific standard that today's entity lookup finds. |

## Not verified

- The real `github-linguist` gem: installing it was refused by the session's permission policy,
  so the prototype is compared with GitHub's API (Seikika only) and tokei, not with Linguist.
- A release-build Rust resolver. The 300 ms budget is met warm; cold, only by a compiled-in
  registry, which was not built.
- The forks' GitHub language statistics (no API access for the forks).

## Friction

- tokei's `source-file` records skip 942 of Seikika's 6,056 tracked files. 429 of those are in
  hidden paths (`.github/`, `.seikika/`) that its default `hidden: false` drops; the rest are
  types tokei doesn't know.
- The pre-commit review found four overstated claims in the first draft of the write-up (the
  load time attributed to Linguist alone, "0 empty answers" made trivial by the repository unit,
  and two tokei counts). They were corrected, and E1 now reports both tokei counts itself.
- The resolver ignores `fileTypeReviewExclude`, so `experiments/**/*.py` gets Python standards.
