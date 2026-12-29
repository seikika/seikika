# Package mutation replay

## Success criteria set before replay

* Preserve the individual outcomes for the consumer, with separate attribution to the package's own passing CEL test portal. Reuse the same mutation IDs and scoring path in both inventories.
* Reject credit when the source, scope, level ladder or resolved rules differ. A failing baseline, missing evidence, dynamic reference or absent test cannot establish detection.
* Account for every original unresolved edit by source and replacement, including the cases already judged equivalent. Preserve the original outcome. Keep additional edits in the current checkout separate.
* For a confirmed gap, show a collector-consistent example that passes under the original check and fails after mutation. Leave impossible or undecidable edits visible and explain the evidence. No weaker checks, exclusions or synthetic detection credit.
* Repeat the portal run, check deterministic output and exercise overrides, broken suites and named inventories in CLI integration tests.

## What the CLI tests

A detection means an assertion passed on the original and returned false
after one edit. The original **rule** may pass, fail or return unknown.
An evaluation error is never a detection. A changed outcome without a
failing assertion is a lead. Only literal score references count.

The CLI matches the installed fragment and file-local scorecard position,
declared target and scope, ordered levels and resolved rules. A renamed
card can match. A different installation, changed threshold or changed
scope cannot. Cards that reference policy also require matching policies.
It replays the same AST edit in each portal with its own names and fixture
sets, after a green baseline. A red package suite gets no credit. No
package action runs. The overall result uses the strongest observation
(killed, error, survived, untested). JSON retains both observations.

This measures rule sensitivity on the two inventories. Package-only
detections cannot certify consumer enrollment, mappings, collection,
downstream behavior or real defect rates. For example, the package can
exercise a nonlocal peer for repo-adoption/assurance. Seikika's computed
review scope selects only its local portal. Check the portal result before
claiming local protection.

## Reproduce

From the repository root with the updated CLI and connectors on PATH,
use the same binaries for all inventories. The first archive reconstructs
the original panel. The second includes changes from main at merge.
The final run uses this change's fixtures. Pin the checkout to this
change for replay. Later changes to the population require a new run.

```sh
set -eu
d=$(mktemp -d)
for rev in 41d55d9d f1c33049; do
  mkdir "$d/$rev"
  git archive "$rev" | tar -x -C "$d/$rev"
  (cd "$d/$rev" && seikika test .seikika --mutations --format json) >"$d/$rev.json"
done
seikika test .seikika --mutations --format json >"$d/final.json"
seikika test .seikika --mutations --format json >"$d/repeat.json"
cmp "$d/final.json" "$d/repeat.json"
ast=experiments/scorecard-mutations/ast
cargo run --locked --manifest-path "$ast/Cargo.toml" -- panel \
  "$d/41d55d9d.json" "$d/f1c33049.json" "$d/final.json" >"$d/results.json"
cmp "$d/results.json" "$ast/package-results.json"
```

The [Rust comparison](src/panel.rs) rejects duplicate or missing keys,
source or replacement drift, baseline status changes, missing witnesses
and lost detections. Four negative controls each failed as expected. I
deleted an edit, duplicated one, changed a replacement and removed a
witness in separate copies of the final report. The original 416 passing assertions yielded 946 edits,
including 667 local detections. The 279 remaining edits comprised 201
survivors, 63 untested edits and 15 evaluation errors. The 420-assertion
merge introduced nine edits, eight already detected locally. The ninth,
review-page/passes-review, now has a direct assertion on page:no-example.

## Observed results

| Historical panel of 279 | Detected | Still open |
|---|---:|---:|
| Existing package tests, before fixture edits | 148 | 131 |
| Additional detections from consumer tests | 103 | 28 |
| Additional package-only detections from new tests | 8 | 20 |

Of the initial 131 misses, 114 survived and 17 produced errors. Existing
inventories already exposed 45 outcome changes, including transitions
involving unknown. The remaining cases needed independent inputs or a
collector review. Sixteen of the 148 existing package detections now
also have a local witness. See the [per-edit receipts](package-results.json).

Across all 955 current edits, 522 passing consumer assertions detected
795 edits. Packages added 140 distinct detections for 935 total,
up from 823 before fixture work. The 20 remaining edits survived.
No combined result was untested or an error. The consumer alone still
had 149 survivors and 11 untested edits. These counts measure this
specific panel after targeted repair, with no held-out estimate.

## Surviving edits

These judgments concern current producers and validated manifests only.
Retain every survivor and reopen when its stated assumption changes.
In particular, the action exemption **is** observable. Both workflow
collectors retain misplaced write permissions in action metadata, while
only a workflow can grant the token. The assurance suite tests that case.

| Card and rule | Edits | Why the distinguishing case cannot currently be produced |
|---|---:|---|
| maintainer-action-deps / pinned-everywhere | 2 | Every action entry originates in a use that adds a pin classification, even for a missing pin. See [workflows.rs](../../../crates/seikika-facts/src/legacy/workflows.rs). |
| maintainer-ci-reliability / still-running | 1 | The [GitHub connector](../../../crates/seikika-connector-github/src/main.rs) always assigns the state key, including a null value if absent upstream. The mapping embeds the whole runs object. Recheck for partial records from other producers. |
| maintainer-dependency / version-bounded | 2 | [deps.rs](../../../crates/seikika-facts/src/deps.rs) inserts a requirement alongside every user, even when the requirement defaults to the empty string. A missing lock entry changes versions, not the requirement count. |
| maintainer-{js,py,rust}-coverage / reported | 3 | [JS](../../../scripts/js-coverage.mjs) and [Python and Rust](../../../scripts/line_coverage.py) compute a rounded percentage with covered lines a subset of counted lines. No valid count exceeds 100 percent. |
| maintainer-page-intent / destination-matched | 1 | [Page inventory](../../../npm/report-ui/scripts/page-inventory.mjs) adds a missing-declaration problem whenever it lacks a source file. A clean route with an empty path cannot arise. |
| maintainer-plugin / mcp-declared | 1 | [plugins.rs](../../../crates/seikika-maintainer-facts/src/plugins.rs) defines schema success as presence AND successful validation. |
| maintainer-task-runner / formatted | 1 | [Task inventory](../../../packages/task-runner/list-tasks.py) reports formatted true for every runner without a formatter. |
| meta-campaign and meta-scorecard / in-track | 2 | [Validation](../../../crates/seikika-model/src/validate.rs) resolves both references to declared tracks. The name schema rejects an empty track, also confirmed with a temporary manifest. |
| meta-campaign / dated | 1 | The same validator checks each supplied end with is_ymd. An empty string fails validation. |
| meta-connector / has-fixtures | 2 | At least one record kind is required. [model.rs](../../../crates/seikika-cli/src/model.rs) lists missing kinds if neither local nor shipped counts cover them. |
| meta-waiver / not-lapsed | 1 | [Derivation](../../../crates/seikika-derive/src/lib.rs) filters null top-level mapped values. A null lapse becomes an absent field. The new inventory includes an active waiver with a null lapse. |
| user-cli / exercised and structured-output | 3 | [User contracts](../../../scripts/user-contracts.py) emits positive counts from observed calls. A missing trace supplies neither a zero nor a matching checked tool. |

The historical [adjudication](ADJUDICATION.md) includes three of these
edits. They count once here. No threshold, applicability expression or
mutation operator was relaxed to improve the result.
