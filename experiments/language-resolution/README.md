# Language resolution: experiments E1 to E4

**Question.** Should Seikika have reserved `Language` and `Unit` kinds and per-portal language
profiles, so that a preflight can answer "what governs this path" from policy, without running
connectors? These four experiments test that idea. The proposal they test is Concept 3 of the
concepts document *Native language support in Seikika* (a Claude artifact, linked from the research
log entry): a Linguist-style language registry with `.gitattributes` overrides, ecosystem units
discovered from manifests, and manifest `languages:` profiles with dialects and run modes.

**Layer and scope.** This is maintainer SDLC work on the operator surface (preflight, D01M92F2SKX621PH8DS7DBGBWTM,
D01M966B03WA8JCCJAVN84VF4HD). It is about the **box**: classifying, attaching and remembering.
The tools (tokei, the GitHub languages API, the ecosystem manifests) are measured, not changed.
The work is bottom-up at one repository (Seikika for Seikika), with three open-source forks as
the "vastly different portals". Nothing here is decided. The prototypes are Python, so their
timings are an upper bound for a Rust build.

## 1. Conclusion

**The idea holds. Classification and unit discovery are cheap, accurate and portable. A
resolution-only preflight names a standard beyond the two repository-wide scorecards for 31
of 32 sampled files; today's preflight names any standard for 18. On its own, though, it loses
file-specific standards that today's entity-backed preflight finds.** So resolution should be a
first pass in front of the entities it attaches to, not a replacement for them.

| | Bar (set in the concepts doc) | Result | Verdict |
|---|---|---|---|
| E1 classify | match GitHub's languages API and tokei | within **0.07 pp** of GitHub's byte share for every language on S4S (only `jq`, two ambiguous files, missing); **96.4–99.9 %** agreement with tokei on files both classify | pass |
| E2 units | reproduce the hand-written `units` and attach to the portal's kinds | **every** hand-listed crate, npm package, standard package and plugin found; 37/37 crates and 14/15 `package-json` entities attached | pass, one exclusion lesson |
| E3 profiles | every type from `seikika tools coverage` gets a profile or an explicit exclusion; `.rs` gets one | `.rs` complete (397/397); **37 of 56** in-scope types complete; 129 files (3.4 %) in 19 types undecided | partial |
| E4 preflight | 32-file sample: p50 ≤ 300 ms in a release build; only out-of-policy files empty | **31 of 32** name a standard beyond the repository-wide ones (today 18 of 32 name any); warm p50 **3.1 ms**; cold Python CLI p50 539 ms, 523 of it loading the context (about 350 of that is Linguist's YAML) | pass warm; the cold budget needs a compiled-in registry |

What changes in the proposal:

1. **Units stack.** Codex has a Bazel target and a Cargo crate in the same 121 directories. A
   directory may hold several units, one per ecosystem.
2. **Exclude per kind, not per path.** A blanket `experiments/**` exclusion hid one maintained
   `package.json` from attachment (E2) and the `maintainer-example` standard from two READMEs (E4).
3. **The registry must be extensible.** Six portal-specific types are unknown to Linguist
   (`.ndjson`, `.fga`, `.cel`, `.ambr`, `.hog`, `.golden`). The profiles add the first three.
4. **Ambiguity needs a tie-break.** 4, 13, 0 and 10 files stay ambiguous after Linguist's
   heuristics; Codex's 11 `.rs` files fail Linguist's own Rust heuristic. Linguist's
   `popular.yml` would settle them without the Bayes classifier.
5. **tokei's file list is not the tracked-file list.** tokei has no record for 740–1,708
   tracked files per repository. Its default `hidden: false`, which skips `.github/` and
   `.seikika/`, explains most of gh-aw's gap (1,182 of 1,300) and under half of the others';
   the rest are types tokei doesn't know, such as Codex's 536 Jest snapshots.
6. **Filename dialects carry standards.** Resolution lost a file-specific standard on 8 of the
   32 files: `Cargo.lock` (advisories), `mise.toml` (task runner), `CHANGELOG.md` (docs),
   example READMEs, `seikika-package.yaml` and a library's `package.json`. These come from
   entity rows today. Either profiles grow filename dialects for them, or preflight keeps the
   entity lookup after resolution.

**Follow-ups.** Two experiments test the risks left open here:

| | Question | Result |
|---|---|---|
| [E5: Rust spike](rust-spike/README.md) | Does a compiled-in registry meet E4's cold budget? | **Pass**: a fresh release process answers in 15 ms p50 (ancestor-only unit discovery) or 30 ms (all manifests), against a 300 ms bar; same answers as Python on 32 of 32 files |
| [E6: Codex profile](codex/README.md) | Does the profile format fit a repository unlike ours, from its own sources? | Format **passes** with eight additive keys; coverage and per-file checks **fail** their registered bars because Codex's own CI checks nothing on 5.5 % of its files |
| [E7: built resolver](../../docs/research-log/2026-12-09-language-resolution-e7-the-built-resolver-against-the-prototype.md) (`e7_compare.py`) | Does `seikika resolve`, through `seikika-linguist`, agree with the prototype and GitHub? | **Pass**: same language on 5,807 of 6,029 text files; every difference is the portal's registry or `prefer`, rules the prototype never ported, or one case bug the fork has fixed; shares within 0.02 points of GitHub's; 23 ms p50 for one path |

## 2. Method

| Step | Script | Inputs | Output |
|---|---|---|---|
| E1 | `e1_classify.py` over `linguist.py` | Linguist rule files; a checkout; tokei `source-file` records; GitHub's `/languages` | `files.ndjson`, `summary.json` |
| E2 | `e2_units.py` over `units.py` | a checkout; operator `--extra` adapters; the hand list; workspace connector records | `units.json`, `summary.json` |
| E3 | `e3_profiles.py` | `profiles.yaml`; `seikika tools coverage --format json` | `summary.json` per file type |
| E4 | `e4_preflight.py` over `resolve.py` | the three above; `.seikika/results.json`; the 32-file sample | `answers.json`, `summary.json` |

- **Linguist.** The prototype reads Linguist's own `languages.yml`, `heuristics.yml`,
  `vendor.yml` and `documentation.yml` and applies override → modeline → filename → shebang →
  extension → heuristics, then stops: a file still ambiguous is reported with its candidates.
  Ruby regular expressions are translated (`ruby_re`). Known gaps against Linguist: no XML or
  Manpage strategy, no `generated.rb` (only `linguist-generated` marks generated files), no
  implicit lowercase-hyphen alias for `linguist-language`, `linguist-vendored=false` cannot
  cancel a vendor path, and heuristics read the whole file instead of the first 50 KiB. Installing the real `github-linguist`
  gem was refused by the session's permission policy, so E1 compares against GitHub's API and
  tokei instead of Linguist itself.
- **Units.** Cargo, npm (pnpm and `workspaces`), Python (`pyproject.toml`), Go (`go.mod`),
  Bazel, Helm and Terraform adapters, plus operator `--extra ECO=MANIFEST` adapters. An extra
  value with a `/` is a path suffix (`.seikika/seikika.yaml` finds nested portals). Workspace
  roots are units but not projects; the repository is the last owner of every file.
- **Profiles.** `profiles.yaml` was written from ten S4S sources, and every entry cites one with
  `source:`: review languages, rule assignments, capability rows, the tool catalog, the workspace
  connector config, recipes, consumers, Open Code Review checklists, `AGENTS.md` and the standards.
  `attach:` maps unit ecosystems to the portal's subject ids. `exclude:` entries without a source
  are proposals that need an owner's sign-off.
- **Sample.** E4 uses the 32 paths of the preflight research log of 2026-12-08, so its answers
  can be compared row by row (`results/e4-vs-preflight.json`).

### Pins

| Input | Pin |
|---|---|
| Linguist rule files | tag `v9.8.1`; sha256 `languages.yml` `bd94f41e…`, `heuristics.yml` `c86dd93b…`, `vendor.yml` `4d59676f…`, `documentation.yml` `700d66ff…`, `popular.yml` `e81d08d0…` |
| Seikika (E1, GitHub comparison) | `main` at `3ea406e2b5f0`, the commit GitHub's API reported on |
| Seikika (E2–E4) | branch `ccr-a74218cd-i7j7z0` at `f922f6dfc688`; baseline `.seikika/results.json` of 2026-12-08 |
| Codex fork (upstream `openai/codex`) | `859dbe27616c593238bad63be63e13a2d80579d9` |
| gh-aw fork (upstream `github/gh-aw`) | `f9c40ded58fea616fb8a9e14fb79480b6aafe26f` |
| PostHog fork (upstream `PostHog/posthog`) | `153f1b8d3a427aea26d8df84e8d9c57cead0a1e0` |
| Python | 3.13 with PyYAML 6.0 |

## 3. Results

### E1: classification

| Repository | Files | Ambiguous | ms per file | tokei agreement (both classify) | Tracked files with no tokei record | of them in hidden paths |
|---|---|---|---|---|---|---|
| Seikika | 6,056 | 4 | 0.28 | 99.6 % (5,093 / 5,111) | 942 | 429 |
| Codex | 4,770 | 13 | 0.24 | 96.4 % (3,870 / 4,013) | 740 | 132 |
| gh-aw | 5,141 | 0 | 0.23 | 99.9 % (3,838 / 3,841) | 1,300 | 1,182 |
| PostHog | 22,730 | 10 | 0.63 | 98.4 % (20,687 / 21,013) | 1,708 | 559 |

- Disagreements are mostly names: Bazel/Starlark (131 in Codex), Sass/SCSS (227 in PostHog),
  Jinja2/Jinja. The real ones are `tsconfig.json` (JSON with Comments), `requirements.txt` (Pip
  Requirements), OpenAPI YAML and PL/pgSQL.
- Outside hidden paths, the files tokei skips are types it doesn't know: Jest snapshots (536 in
  Codex), diffs, TSV, CSV, and files with no recognised extension.
- Against GitHub (S4S only; the forks' API was not reachable): 17 of 18 languages, all shares
  within 0.07 pp. Rust 54.00 vs 54.04, Python 16.71 vs 16.77, Vue 9.19 vs 9.12.

### E2: units

| Repository | Units | Stacked directories | Workspace roots | Discovery |
|---|---|---|---|---|
| Seikika | 39 cargo, 30 standard-package, 14 npm, 8 portal, 3 terraform, 2 helm, 1 python, 1 go, 1 plugin | 0 | `package.json` | 37 ms |
| Codex | 127 bazel, 121 cargo, 5 npm, 3 python | 121 (bazel + cargo) | 2 | 46 ms |
| gh-aw | 3 npm, 2 go (the root `go.mod` is a real unit) | 1 | 0 | 21 ms |
| PostHog | 95 npm, 53 cargo, 6 python, 3 go, 3 terraform | 3 | 2 | 101 ms |
| nested-monorepo | 4 portals (via `.seikika/seikika.yaml`) | 0 | 0 | <1 ms |

- On S4S every hand-listed unit was found; discovery also found two maintained manifests missing
  from the hand list (the root workspace and `examples/catalog-ui-extensions/performance`).
- Attaching to the portal's entities: 37/37 crates, 14/15 `package-json`. The missing one,
  `experiments/typescript-builder/package.json`, was hidden by the blanket experiments exclusion.
- Owner lookup for a file costs about 0.01 ms.

### E3: profiles

| Outcome | Files |
|---|---|
| Dialect (a language profile narrowed by path) | 1,475 |
| Language profile | 1,759 |
| Excluded with a cited source | 1 (`.seikika/results.json`) |
| Excluded by a proposal awaiting sign-off | 339 |
| Binary | 43 |
| **Undecided** | **129** |

Undecided files by language: Markdown 43 (`.changeset/`, issue templates), SVG 23, TOML 16
(`.cargo/config.toml`, `dist-workspace.toml`), ignore lists 16, SQL 7, CODEOWNERS 5. None of the
ten sources says what governs them, which is itself a finding: these are the files a preflight
answers with the repository's standards only. `e3_profiles.py` keys file types slightly
differently from `seikika tools coverage` on 4 files (`.json` 166 vs 164, a `.yml`, a
`Dockerfile`), so a type counted complete may hide one undecided file.

### E4: preflight from resolution

| Measure | Value |
|---|---|
| Answers naming a standard beyond the repository-wide ones | 31 of 32 (today's preflight names any standard for 18 of 32) |
| Load (Linguist about 350 ms, `git ls-files`, units, profiles, baseline) | 523 ms |
| Warm resolution p50 / p95 / max | 3.12 / 4.63 / 5.16 ms |
| Cold CLI, one process per file, p50 / max | 539 / 571 ms |
| Files losing a standard today's preflight lists | 8 (see §1, item 6) |

- `crates/seikika-cli/src/install.rs` now resolves to Rust, the `seikika-cli` crate, seven
  scorecards (four with a baseline row; Rust coverage, SDK docs and module coupling have none
  for this crate) and five checks, one of them runnable now.
- The repository unit attaches `maintainer-repo` and `maintainer-supply-chain` to every path,
  so no answer is ever empty; the bar is read here as "a standard beyond those two". Only
  `CHANGELOG.md` misses it, and today's preflight gives it `maintainer-docs`.
- `.seikika/results.json` is marked excluded, with its reason, but the prototype still lists
  the repository's standards and the osv check for it: exclusion is reported, not applied.
- `experiments/package-registries/resolve.py` gets the Python standards, although `fileTypeReviewExclude`
  puts `experiments/` out of Python review. The resolver doesn't read that exclusion yet.

## 4. Reproduce

```sh
S=$(mktemp -d)                      # scratch
R=$S/linguist                       # Linguist rule files, tag v9.8.1
mkdir -p $R && for f in languages heuristics vendor documentation popular; do
  curl -sSf -o $R/$f.yml https://raw.githubusercontent.com/github-linguist/linguist/v9.8.1/lib/linguist/$f.yml
done
cargo build --release -p seikika-cli -p seikika-connector-tokei -p seikika-connector-workspace

# E1: tokei records, then classify (repeat per checkout; --github needs `gh api repos/OWNER/REPO/languages`)
(cd CHECKOUT && target/release/seikika connector drive --kinds source-file \
  --config '{"root":".","files":true}' -- target/release/seikika-connector-tokei) > $S/tokei.ndjson
python3 e1_classify.py $R CHECKOUT $S/e1 --tokei $S/tokei.ndjson [--github $S/github.json]

# E2: units (S4S flags shown; forks need none)
python3 e2_units.py /path/to/seikika $S/e2 --exclude 'experiments/**' --exclude 'packages/*/tests/**' \
  --extra standard-package=seikika-package.yaml --extra agent-plugin=plugin.json \
  --extra seikika-portal=.seikika/seikika.yaml \
  --hand crate='crates/*' --hand standard-package='packages/*' --hand plugin='plugins/*' \
  --hand npm-package='npm/*,sites/*,scripts/github-emulate,scripts/playwright-ci,scripts/release,extensions/connectors/node,examples/catalog-ui-extensions,examples/cloudflare-containers' \
  --entities $S/workspace.ndjson   # seikika connector drive --kinds crate,package-json … seikika-connector-workspace

# E3 and E4
target/release/seikika tools coverage . --format json > $S/coverage.json
python3 e3_profiles.py $R /path/to/seikika profiles.yaml $S/coverage.json $S/e3
python3 e4_preflight.py $R /path/to/seikika profiles.yaml results/e4-sample.txt $S/e4 --cold 32
python3 resolve.py $R /path/to/seikika profiles.yaml crates/seikika-cli/src/install.rs

# E7: the built resolver on a clean worktree holding the branch's portal (results/e7-seikika.json)
git worktree add --detach $S/wt origin/main && cp .seikika/seikika.yaml $S/wt/.seikika/
python3 e7_compare.py $R $S/wt "$(git rev-parse --show-toplevel)/target/release/seikika" $S/e7.json --github $S/github.json --portal .seikika
```

`results/` holds each run's `summary.json` (absolute paths replaced by the pins above), the E4
answers, and the row-by-row comparison with today's preflight. The per-file records of the forks
are not committed.
