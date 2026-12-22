# Can Seikika find a project's checks?

**No arm met the registered targets.** Keep discovery advisory. It found twice as many supported entry points with the library, but a reader following the first citation would have landed on an unsuitable check three times. Do not turn inferred coverage into a passing gate.

## Method and result

[Registration](README.md) landed locally in `3618e320`. An independent review found the grader would accept invented citations. The [amendment](grade.py) in `23a5dfd9` fixed the scoring protocol before implementation and any scored run. Detector `bcc1e881` was frozen before inspecting results. The commit order records local registration, without an external timestamping service.

### Public replay references

The local registrations and frozen detector above use their original IDs. GitHub declined the original email metadata. Republished commits use the author's no-reply address, with identical trees, review trailers and dates. The local and public IDs below name the same content.

| Stage | Local | Public |
|---|---|---|
| Initial registration | `3618e320` | `93fc8a8d` |
| Amendment | `23a5dfd9` | `a75db26e` |
| Frozen CLI | `bcc1e881` | `baa8908d` |

The catalog gives this experiment silver. The deterministic replay checks repeated execution of the same detector against the same manual labels. We did not preregister repeated independent labeling rounds or freeze every reviewer prompt under [protocol 2](../../docs/design/dx-benchmarks.md). The independent audit checks reproducibility on these labels. It cannot establish that another panel would make identical judgments.

Three reviewers examined ten projects apiece without predictions. A separate curator nominated [task files](annotations.json) without labels. A site reviewer checked the first citation per positive. An independent auditor replayed the detector, recomputed counts and ran the controls. Separation was procedural in a shared workspace. The [sample](sample.json) was selected by name outside the prior study, ten JavaScript, ten Rust and ten mixed selections. The only external test was reading pinned text snapshots. No third-party project code ran.

All 90 repository and practice pairs were judged, 31 positive and 59 negative. All tree hashes matched. All three arms repeated identically on all 30 projects.

| Detector | Supported / cited | Precision | Recovered / present | Recall | Required P / R |
|---|---:|---:|---:|---:|---:|
| Root tasks | 13 / 13 | 100% | 13 / 31 | 41.9% | 98% / 80% |
| Library | 26 / 29 | 89.7% | 26 / 31 | 83.9% | 98% / 80% |
| Library with hints | 26 / 29 | 89.7% | 26 / 31 | 83.9% | 98% / 95% |

Seven hints across five projects, median zero and maximum three. Four were justfiles already searched. Only wasm-bindgen's raw inventory changed. No first citation improved. This tests the value of additional file paths. It leaves open whether declarations describing scope or command delegation would help.

| Library family | Supported | Calls | Present |
|---|---:|---:|---:|
| Lint | 6 | 6 | 6 |
| Type checking | 8 | 10 | 11 |
| Clippy | 12 | 13 | 14 |

## What went wrong

- For napi-rs the first TypeScript citation was an example. For wasm-bindgen it was a declaration test fixture. For dprint the first Clippy citation was generated. Each project had valid evidence elsewhere. Ignoring the site requirement would give 29/29 precision and 29/31 recall, masking all three failures.
- The scanner also missed dprint's Deno check and the Tauri plugins workspace's variable-based Cargo invocation. The Deno label is debatable under the registered compiler definition. Removing it gives 26/30 recall. Counting two excluded delegated type-test runners (nz and TSTyche) instead as additional positives gives 26/33 or 78.8%, below the 80% bar. Neither change rescored the benchmark.
- This is a small purposive sample with one original reviewer per project. A negative label can miss a check. These measurements cannot establish effective file coverage, CI enforcement, execution success, or population accuracy.

Inspect the [project judgments](judgments.json), [calls](predictions.json), [site decisions](sites.json), [raw output digests](runs.json) and [all disagreements](results.json). The next experiment should resolve the target of a task and distinguish maintained work from examples and generated files, then evaluate on a fresh roster.

## Separate measurement controls

The [registered controls](controls.json) passed on the frozen CLI and on the follow-up build. Each family rejected a regression, accepted a neutral change and returned unknown on missing evidence. These nine small local fixtures can only establish those specific outcomes.

The auditor also supplied [unregistered challenges](counterexamples.py). The frozen build got three of ten right. The follow-up got all ten right.

| Challenge | Frozen | Follow-up |
|---|---|---|
| Unused JS variable, Rust length comparison, direct Rust waiver | All failed as intended | Same |
| ESLint inline rule override, conditional Rust waiver | Both passed | Both failed |
| Harmless comment mentioning a disable directive | Failed | Passed |
| Clean unrelated addition for a checked-file milestone | Passed | Failed |
| Installing ESLint, task name ending in tsc, installing Clippy | Three candidates | Three unknowns |

A diagnostic rerun after these fixes changed one cited location in all three arms. The axe-core test task at package.json line 83 delegates to the direct tsc task at line 84. No yes/unknown decision changed. This is a used sample now. The table above retains the frozen detector and site judgments.

## Replay

For the original gate challenges, use [the last prototype](https://github.com/seikika/seikika/tree/0bc8d288) as the branch checkout. The later package implementation retires the CLI experiment.

From the branch root with Python 3, curl, Git and the [local measurement tools](../../docs/research-log/2026-12-21-gradual-discovery.md), use a fresh temporary directory. Build from the frozen checkout with the normal CLI development prerequisites, including the embedded UI. Keep the evidence files from the branch tip.

```sh
set -eu
e=experiments/gradual-discovery
tmp=$(mktemp -d)
git worktree add --detach "$tmp/src" baa8908d
cargo build --locked --manifest-path "$tmp/src/Cargo.toml" -p seikika-cli --bin seikika --target-dir "$tmp/target"
cli="$tmp/target/debug/seikika"
python3 -B "$e/fetch.py" "$tmp/trees"
python3 -B "$e/grade.py" controls | diff - "$e/receipt.json"
python3 -B "$e/run.py" "$cli" "$tmp/trees" "$tmp/replay"
diff "$tmp/replay/predictions.json" "$e/predictions.json"
diff "$tmp/replay/runs.json" "$e/runs.json"
python3 -B "$e/grade.py" "$tmp/trees" | diff - "$e/results.json"
python3 -B "$e/controls.py" "$cli" | diff - "$e/controls.json"
cargo build --locked -p seikika-cli --bin seikika --target-dir target
python3 -B "$e/counterexamples.py" target/debug/seikika
```

The grader uses the checked-in calls and manual reviews. Compare the replay files first. Any changed site requires fresh human review.
