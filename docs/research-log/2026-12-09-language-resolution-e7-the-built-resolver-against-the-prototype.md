---
date: 2026-12-09
---

# Language resolution E7: the built resolver against the prototype and GitHub

This entry records E7. It reruns E1's classification and E5's timing against the built resolver:
`seikika resolve` (D01M9CRSW2S96VQCG91H9CDSGZN), classifying through the published crate
`seikika-linguist` 0.1.0. Earlier entries:
[E1 to E4](2026-12-09-language-resolution-experiments-e1-to-e4.md) and
[E5 and E6](2026-12-09-language-resolution-follow-ups-e5-and-e6.md). The script is
`experiments/language-resolution/e7_compare.py`, and its output is `results/e7-seikika.json`.

## Question

- Does the built resolver give the same languages as E1's Python prototype and the same language
  shares as GitHub's languages API on the same checkout? Where it differs, which one follows
  Linguist?
- Does a fresh release process still answer inside E4's 300 ms budget, now that it runs the
  manifest's whole `languages` section and the crate's full rule set?

## Verified

Checkout: `seikika/seikika` at `5778f34` (main), with this branch's `.seikika/seikika.yaml`.
GitHub's numbers come from `GET /repos/seikika/seikika/languages` for main. There are 6,074
tracked files.

| Check | Result |
|---|---|
| Same language as the prototype | 5,807 of 6,029 text files (45 binary files agree on binary) |
| Registry languages the portal adds (`NDJSON`, `OpenFGA`, `CEL`) | 219 files. The prototype had no portal: by design |
| `prefer: {.jq: jq}` | 2 files. Linguist's rules alone leave `JSONiq \| jq`; GitHub's Bayesian classifier picks jq |
| `Cinc.Dockerfile` gets no language | 1 file: a bug in the crate. Upstream Linguist lowercases extensions (`language.rb` lines 80 and 170, `heuristics.rb` line 121) and the crate did not. Fixed on the fork in `topic/extension-case` (8df61e6), released as 0.1.1 on fork `main` (b8a1fe7), not yet on crates.io at the time of the run |
| `generated` set only by the built resolver | 14 lockfiles (`Cargo.lock`, `package-lock.json`). Linguist's `generated.rb` flags them (`cargo_lock?`, `npm_shrinkwrap_or_package_lock?`); the prototype never ported those rules |
| Language shares against GitHub | Same language set apart from the registry's `CEL` and `OpenFGA`; largest gap 0.02 percentage points |
| Statuses | profiled 5,217; excluded 425; unprofiled 328; unknown 52; ignored 52; ambiguous 0 |

Timing: a release build, fresh process each run, in one cloud container. The working checkout has
6,120 tracked files.

| Command | p50 | p95 | Runs |
|---|---|---|---|
| `seikika resolve crates/seikika-cli/src/main.rs --portal .seikika` | 23.1 ms | 29.4 ms | 20 |
| Same path with no portal | 6.5 ms | 8.1 ms | 20 |
| `seikika resolve --records --portal .seikika` (the whole checkout: 44 languages, 100 units) | 397 ms | 413 ms | 5 |
| `seikika validate .seikika`, for scale | 96.9 ms | 98.0 ms | 5 |

One resolution is inside E4's 300 ms budget by a factor of 13. It is slower than E5's spike
(15 ms), because it reads every manifest the section names and checks `.gitattributes` along the
path. An earlier build that compiled the whole manifest took 180 ms; `resolve` now reads only
the manifest's `languages` section.

## Not verified

- One checkout and one container; neither Codex nor PostHog was rerun against the built resolver.
- crates.io refused `seikika-linguist` 0.1.1 with 403 at first: the token lacks the scope to
  publish a new version. Later the same day the owner had the fork switched to trusted
  publishing, and its Release workflow published 0.1.1; Seikika now requires it. E7 itself ran on
  0.1.0 and was not rerun, so its one case bug stands as recorded.
- `is_generated` was compared with the Python prototype and with `generated.rb`'s source, not with
  Linguist run in Ruby.

## Friction

- `seikika resolve` takes the checkout from the portal's location. To run E7 on a clean worktree,
  the portal's `seikika.yaml` had to be copied into the worktree. That is the intended behaviour;
  E7's usage text now says so.
- The S4S `languages` section ran with no `prefer` until E7 found the two `.jq` files.
