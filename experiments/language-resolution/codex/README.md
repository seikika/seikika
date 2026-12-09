# E6: a profile for a portal that isn't ours (Codex)

**Status: done.** The bars were registered and pushed (a29f113) before the profile was written;
they are unchanged. The results are in §Results.

**Question.** E3 and E4 profiled only Seikika for Seikika. Does the profile format fit a
repository shaped nothing like ours, written only from that repository's own sources? The
subject is the Codex fork at `859dbe27616c593238bad63be63e13a2d80579d9` (upstream
`openai/codex`): Bazel and Cargo stacked in 121 directories, a pnpm workspace, two Python
projects, `just` as the task runner, and no Seikika portal.

**Layer and scope.** Operator SDLC (adopting Seikika on an existing repository). This is about
the box: the profile format and the resolver. No tool is changed. It tests a proposal that would extend [D01M92F2SKX621PH8DS7DBGBWTM](../../../docs/decisions/D01M92F2SKX621PH8DS7DBGBWTM.md) and
[D01M966B03WA8JCCJAVN84VF4HD](../../../docs/decisions/D01M966B03WA8JCCJAVN84VF4HD.md) and change
[reserved-kinds.md](../../../docs/design/reserved-kinds.md) §2.1; see [the parent README](../README.md).

## Registered bars

| # | Bar | Passes when |
|---|---|---|
| B1 | Sources | Every profile entry cites a file in the Codex checkout that exists at the pinned commit. No Seikika file is cited. |
| B2 | Coverage | Run E3 against `seikika tools coverage` on the Codex checkout. Undecided files ≤ 5 % of in-scope text files, and `.rs`, `.ts`, `.py`, `.bzl` and `BUILD.bazel` files are 100 % decided. Codex has no `.seikika/coverage.json`, so the scope is every tracked file; exclusions must cite a Codex source. |
| B3 | Resolution | On a 32-file sample, every file not excluded gets a language, its innermost unit (both units where Bazel and Cargo stack) and at least one check. Zero empty answers. |
| B4 | Format | The Codex profile needs only additive changes to `seikika-language-profiles/v0`. Every change is listed. A change that alters the meaning of a field S4S's profile uses fails the bar. |
| B5 | No portal | The resolver answers with no `.seikika/results.json`: standing is reported absent, not an error. |

**Reading of B3** (added after the bars were pushed in a29f113 and before the resolver's
first run on the sample; this commit is its first record). The profile's `everyFile` tools (codespell and
the blob-size policy) run on every file, so they would meet "at least one check" for any file.
B3 counts only checks other than those two, as E4's bar was read once its trivial reading was
found.

**Sample.** Seed 6. From tracked, non-binary files at the pinned commit: two per top-level
directory with at least two such files, drawn uniformly within it, then uniform draws from all
remaining files until there are 32. The fork has one commit of history, so a sample of recently
changed files, as E4 used, is not possible.

## Results

**The format fits Codex; Codex's own checks don't cover enough of Codex to meet B2 and B3.**
Every gap below is a file type Codex's CI, task runner and agent instructions say nothing about.
A profile can't cite a check that doesn't exist, so those files are undecided. B2 and B3, as
written, measure the repository's governance as much as the format, and that is the main lesson
for the full build: a profile written from an adopter's own sources is an audit of the adopter.

| # | Bar | Result | Verdict |
|---|---|---|---|
| B1 | Sources | 74 sources and checklists, every file, heading and line resolves (`results/sources.txt`); no Seikika file cited | pass |
| B2 | Coverage | 264 of 4,762 text files undecided (5.54 %); `.rs` 2,080/2,080, `.ts` 570/570, `.bzl` 3/3 and every file named `BUILD.bazel` decided; `.py` 9 of 123 undecided (scripts inside `.codex/skills`); four `*.BUILD.bazel` files have no language, because Linguist matches Starlark by exact file name; 30 of 77 file types complete | **fail** |
| B3 | Resolution | 32 of 32 get a language and their units; every sampled file in a stacked Bazel + Cargo directory gets both units; 17 of the 31 files not excluded get a check beyond the two every-file tools | **fail** (14 files) |
| B4 | Format | eight additive keys (below), no S4S field changes meaning; one limit found: dialects don't compose | pass |
| B5 | No portal | no `.seikika/results.json`: `baseline` is `null`, standards empty, no error | pass |

The 14 files B3 fails on: two `.codex/skills` files, two `.devcontainer` files, an issue
template, `CODEOWNERS`, two `.vscode` files, three shell scripts, two DotSlash launchers and
a third-party licence. Nothing in Codex checks any of them except the blob-size policy and, for
some, codespell (whose own skip list leaves out `.github/`, lockfiles, frames and snapshots).
The resolver says exactly that, which is what an agent editing one should hear.

Undecided files by language: Markdown 94 (mostly `.codex/skills` and `codex-rs/skills`), JSON 25,
YAML 24, Shell 24, no language 23, TOML 20, Python 9, ignore lists 7, PowerShell 6, Text 6.

### Format additions

| Key | Why Codex needs it | S4S |
|---|---|---|
| `registry.<L>.overrides` | `.snap` files are `insta` snapshots, which Linguist calls Jest snapshots | unused |
| `registry.<L>.filenames` | `.bazelrc`, `.bazelversion` and `.bazelignore` | unused |
| `registry.<L>.interpreters` | `#!/usr/bin/env dotslash` launchers, unknown to Linguist | unused |
| `prefer.<ext>` | the 11 `.rs` files Linguist's Rust heuristic leaves ambiguous | unused |
| `everyFile` | codespell and the blob-size policy run on every file but decide none | unused |
| `everyFile[].skip` | codespell's own `skip` list leaves out `.git*`, lockfiles, frames and snapshots | unused |
| `exclude[].except` | Codex writes the Bazel files inside its vendored and V8 trees | unused |
| `review.checklists` | Rust has five review sources: `AGENTS.md` and four `code-review-*` skills | one `checklist` |

**Limit: dialects don't compose.** `README.md` is both a root document (Prettier) and the
README (ASCII and table-of-contents checks). The first matching dialect wins, so the profile
lists `readme` first and repeats Prettier in it. A full build should let a file take every
dialect that matches, with the language's own tools once.

### Changes after the first run

The first run and the pre-commit review found five mistakes in the profile, all fixed before
the numbers above:

1. **Linguist's `vendored` flag is not "vendored code".** Its vendor list also matches `.github/`
   and `.vscode/`, which Linguist leaves out of language statistics. Excluding by the flag hid
   issue templates, `CODEOWNERS` and editor settings, and made B2 look like a pass (4.05 %
   undecided). The profile now excludes `codex-rs/vendor/**` and `third_party/v8/**` by path.
2. **DotSlash.** Two launchers had no language; the registry now names the interpreter.
3. **codespell doesn't run everywhere.** The resolver listed it for files its `skip` list leaves
   out; the profile now copies that list (review finding).
4. **`third_party/**` was wider than its source.** `MODULE.bazel:325` points Bazel at
   `third_party/v8` only; the exclusion now names that tree, so `third_party/wezterm/LICENSE`
   counts against B3 (review finding).
5. **Codex's own Bazel files were excluded** with the trees around them. `except` keeps
   them in, which exposed the four `*.BUILD.bazel` files Linguist can't classify (review
   finding).

### Timing

Python prototype, this container: warm resolution p50 2.26 ms (p95 3.14); a fresh process
p50 527 ms, of which 428 ms is loading the context. The Rust spike (`../rust-spike/`) measures the
compiled-in alternative.

## Reproduce

```sh
S=$(mktemp -d); R=/path/to/linguist-v9.8.1; C=/path/to/codex   # at 859dbe27616c
python3 check_sources.py profiles.yaml $C
python3 sample.py $C > $S/sample.txt          # equals results/sample.txt
(cd $C && seikika tools coverage . --format json) > $S/coverage.json
cd .. && python3 e3_profiles.py $R $C codex/profiles.yaml $S/coverage.json $S/e3
python3 e4_preflight.py $R $C codex/profiles.yaml codex/results/sample.txt $S/e4 --cold 32
```
