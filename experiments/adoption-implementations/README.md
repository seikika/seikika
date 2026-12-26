# Independent file-size implementations

Freeze this protocol, grader, local package and verbatim prompts together before collecting answers.
Test one narrow operator decision. Does an execution reminder improve file-size configurations over a
scope checklist? Both see the same capability reference and policy. Each arm gets three fresh GPT-6
contexts with no conversation, tool use or feedback, one JSON answer each in AB, BA, AB order.
Use the prompt body without the terminal newline. Keep cases out of the messages. Record all outputs,
including refusals and invalid configurations, which fail. Invalidate a round for tool use or a harness
failure. This is instruction isolation in a shared checkout. No cost or population claim.

Each answer must work unchanged across the three Rust trees from the adoption replay.
Compare all actual file-size rows against tracked Rust paths, independently enumerated in Python.
Add a 501-line root file and nested workspace file, a 500-line file, an oversized maintained file under a nested generated directory, two oversized files under the
excluded root and an oversized unrelated file. Require exact enrollment, the four named decisions
and a successful baseline update. Then suppress the new workspace file at collection. Require a
coverage verdict naming exactly that subject and a refused update with unchanged baseline.
A configuration succeeds only on all checks on all three trees. The hypothesis holds if B succeeds
at least twice more than A, fails otherwise. Publish per-arm minimum, median and maximum successful
trees and all receipts. An independent reviewer applies the bar. A tie at full marks leaves the
value of the reminder in harder settings open.

## Replay the completed trial

Use the 0.18 source build and its local connectors. The portable 0.18 release
never shipped. Set `SOURCES` to an absolute directory containing the pinned
trees from `python3 experiments/gradual-discovery/fetch.py SOURCES`. Use a
checkout with the merge of #873 in its history. That merge preserves the
package, grader, prompts, answers and receipts together. Later release
writers change the live package manifest.

From the repository root, unpack those inputs into a fresh directory.
Compare the controls and trials separately. The grader writes to the copy.

```sh
set -eu
rev=7d1883b21ab2969ef85ab8c6f23fdcbeb782b93d
study=experiments/adoption-implementations
out=$(mktemp -d)
git archive "$rev" "$study" experiments/gradual-discovery/trees.sha256 \
  packages/file-size > "$out/inputs.tar"
tar -xf "$out/inputs.tar" -C "$out"
python3 -B "$out/$study/grade.py" "$SOURCES"
cmp "$study/controls.json" "$out/$study/controls.json"
python3 -B "$out/$study/grade.py" "$SOURCES" "$out/$study/answers.json"
cmp "$study/results.json" "$out/$study/results.json"
```

Calibration challenges incomplete discovery, a floating-point limit, an overbroad exclusion,
a correct selection with silent collector loss and an inventory-backed implementation.
The experiment supplies roster generation and the surrounding portal. It cannot measure an
operator's ability to write those, assess intent or maintain policy over time.

Status — [Completed](RESULTS.md) under the [DX benchmark protocol](../../docs/design/dx-benchmarks.md) frozen at `9afb0379`. Both reminders tied.
