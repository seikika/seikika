# A tie in discovery and in choosing CI checks

Neither comparison cleared its [registered bar](README.md). Use the inventory
as a review aid. Keep the existing adoption checks in CI. We have no evidence
here that adding a Seikika review prevents another escape.

We froze the study at [fc1ebc08](https://github.com/seikika/seikika/commit/fc1ebc08381c3ce52d1db15d70228b619aa995f7)
before collecting labels or exposing participants. We used local source exports
of six public projects. No upstream job or project code ran.

## What the two readers found

Both readers repeated byte for byte. They agreed on all nine pairs.
Each matched four of five active pairs and all four empty pairs.
Each found six of eight labeled routes with no extras. The improvement
target was two additional exact active pairs with no more false routes.

| Project | Independent label and evidence | Both readers |
| --- | --- | --- |
| execa | main.yml line 38 calls npm:type. Its lint script uses XO. | Exact types and empty lint |
| defu | ci.yml lines 22 and 24 lead to oxlint, oxfmt and tsgo outside the declared vocabulary. | Both empty |
| axios | run-ci.yml line 35 and AGENTS.md line 24 call npm:lint. The guide also recommends focused ESLint. | Exact lint |
| axios | run-ci.yml lines 203 and 242 call npm:test:module:cjs and npm:test:module:esm. Both suites invoke tsc. | Missed both CI routes |
| thiserror | ci.yml line 102 calls Clippy directly under a condition that excludes PRs. | Exact declaration |
| bytes | The Clippy step in ci.yml is commented out. | Empty |
| log | main.yml lines 61 and 62 call Clippy directly. | Exact declaration |

A separate reader traced the [pinned sources](pins.json) without predictions.
In axios the two typings.module tests reach a compiler through a Node helper.
We counted these as literal wrappers and excluded prose mentions of suites.
We counted the guide's focused ESLint recommendation despite its placeholder
path. Dropping that route would give both readers the same extra route.
Excluding both test wrappers would leave both readers tied at four of four
active pairs. Empty cells say little about actual quality checks.

## Choosing policy and maintaining the helpers

All nine authors picked lint, strict and targets. All nine fresh maintainers
kept that set. Each policy blocked all five adverse probes and admitted both
healthy probes at both phases. Every delivery also passed Node and Rust
examples, ESLint, strict TypeScript and Clippy. There were zero invalid
submissions, escaped defects, false blocks or policy changes in this sample.

| Condition | Successful pairs | Calls per pair | Bytes per pair | Seconds per pair |
| --- | --- | --- | --- | --- |
| Ordinary maintenance | 3/3 | 8, 8, 8 | 2386, 2279, 2227 | 46, 70, 67 |
| Direct CI plus docs | 3/3 | 8, 9, 8 | 2410, 2416, 2465 | 57, 57, 78 |
| Seikika support | 3/3 | 10, 10, 10 | 2674, 2778, 2720 | 74, 69, 64 |

Within each arm the columns list attempts 1 to 3.
Calls ranged from 8 to 10, bytes from 2227
to 2778 and approximate elapsed time from 46 to 78 seconds per pair.
We added the two phase durations from the group launch marker to answer
file modification, rounded to seconds. These include dispatch and contention.
Calls are self-reported. Bytes count the original answer files before JSON
formatting. Tokens and participant preference were unavailable.

The two-pair advantage was impossible once both rivals solved every case.
The menu specified target scope and the rollout text gave strong hints.
Both helpers were synthetic additions on the same two projects. Three repeats
do not give three different policies or teams. An independent reviewer could
recognize Seikika language in three shuffled submissions. Access limits relied
on instructions. No exposure violation was reported. The four examples per
language cannot establish correctness for every possible count.

## What to change

The ordinary and direct arms flagged future file extensions or nested paths.
The Seikika arm still traced XO or conditional Clippy by hand. Keep the
existing membership regression tests. For the next trial, let maintainers
choose scope from real changes with competing obligations and write the
commands themselves. Test enrollment when a file moves or a target appears.
For discovery, try a reviewed declaration that binds a test runner to its
source files. Require a new sample before calling that an improvement.
Keep extra standards advisory while review cost and benefit remain uncertain.

## Check the result

Read the [independent audit](audit.md), [labels and predictions](field.json),
[all submissions](answers.json), [observations](observations.json) and
[grades](results.json). Run from this directory.

```sh
python3 -B grade.py controls | cmp - receipt.json
python3 -B grade.py replay | cmp - results.json
```

We repeated the native probes and matched the frozen exits. The replay
checks recorded outcomes. Review the small function bodies before any
native rerun as described in the [protocol](README.md).

## Replaying the two readers

The [study directory](reader/) holds the original comparator, experimental
reader and declarations. Both trials use those fixtures. The fixtures retain the
original workflow context function and use the package's task file helpers. The original
comparison predates Cargo alias support in the package. Use the archived
readers for replay. The unused snapshot join was removed because it
accepted unrelated reports. The route export omitted trigger warnings. Keep those outputs for research.

With the [pinned trees](README.md#run-conditions-and-replay) under DIR,
compare predictions with the two recorded sets. The independent labels
remain in `field.json`. Run from this directory with jq available.

```sh
python3 -IB -m unittest discover -s reader/tests
python3 -IB run.py DIR field > DIR/predictions.json
jq -S 'del(.reference)' field.json | cmp - DIR/predictions.json
```
