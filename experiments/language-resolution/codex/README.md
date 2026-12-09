# E6: a profile for a portal that isn't ours (Codex)

**Status: bars registered before the profile was written** (2026-12-09). Results follow below
once the run is done; the bars are not edited after that.

**Question.** E3 and E4 profiled only Seikika for Seikika. Does the profile format fit a
repository shaped nothing like ours, written only from that repository's own sources? The
subject is the Codex fork at `859dbe27616c593238bad63be63e13a2d80579d9` (upstream
`openai/codex`): Bazel and Cargo stacked in 121 directories, a pnpm workspace, two Python
projects, `just` as the task runner, and no Seikika portal.

**Layer and scope.** Operator SDLC (adopting Seikika on an existing repository). This is about
the box: the profile format and the resolver. No tool is changed.

## Registered bars

| # | Bar | Passes when |
|---|---|---|
| B1 | Sources | Every profile entry cites a file in the Codex checkout that exists at the pinned commit. No Seikika file is cited. |
| B2 | Coverage | Run E3 against `seikika tools coverage` on the Codex checkout. Undecided files ≤ 5 % of in-scope text files, and `.rs`, `.ts`, `.py`, `.bzl` and `BUILD.bazel` files are 100 % decided. Codex has no `.seikika/coverage.json`, so the scope is every tracked file; exclusions must cite a Codex source. |
| B3 | Resolution | On a 32-file sample, every file not excluded gets a language, its innermost unit (both units where Bazel and Cargo stack) and at least one check. Zero empty answers. |
| B4 | Format | The Codex profile needs only additive changes to `seikika-language-profiles/v0`. Every change is listed. A change that alters the meaning of a field S4S's profile uses fails the bar. |
| B5 | No portal | The resolver answers with no `.seikika/results.json`: standing is reported absent, not an error. |

**Sample.** Seed 6. From tracked, non-binary files at the pinned commit: two per top-level
directory with at least two such files, drawn uniformly within it, then uniform draws from all
remaining files until there are 32. The fork has one commit of history, so a sample of recently
changed files, as E4 used, is not possible.
