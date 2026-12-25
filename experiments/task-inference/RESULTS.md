# What a named task tells us

The [plan](README.md) at `f97bdacc` asked for the last named task behind a CI step
and an agent instruction. We froze the reader at `96c48d1c` before measuring it.
Each point requires both callers to match. Each column has eight synthetic projects.

| Method | Initial exact pairs | After edits | Runs |
| --- | --- | --- | --- |
| Shell inspection | 8 / 8 / 8 | 8 / 8 / 8 | 3 agents |
| Static reader | 7 | 7 | 2 identical replays |
| Shell with inventory | 8 / 8 / 8 | 8 / 8 / 8 | 3 agents |

Triples give minimum, median and maximum. All methods cleared the seven required
cases. Only six answers changed. Case c stayed identical. In h the caller changed
but still reached the same task. In d both callers reached a JavaScript wrapper.
It first ran the compiler, then only printed text. The reader returned unknown in
both states. Every agent read through that boundary. Giving agents the inventory
showed no accuracy gain here. We did not measure effort.

We used the [same prompt](prompt.md) with fresh agents and both phases together.
The launch order by pair was shell first, assisted first, shell first. Limits were
six calls and five minutes. Isolation and limits relied on instructions in a shared
workspace. All six answers matched, so we transcribed the common JSON once and
copied it to each run file. We hashed the [submissions](runs) before grading.
These are answers, without shell transcripts. An independent reviewer checked
all 32 caller labels, the saved answers, [scores](results.json), grader controls
and byte replay. Anyone could read the fixtures during development. This small
calibration gives no estimate for unfamiliar projects. The [previous 30-project
result](../gradual-discovery/RESULTS.md) still stands.

## Replay

Keep the submissions from this revision. For the original measurement run the first
two commands from the frozen reader revision, then compare from this revision.
Use Python 3.11 or later with PyYAML.

```sh
trial=$(mktemp -d)
python3 -B experiments/task-inference/run.py "$trial/replay"
cmp "$trial/replay/detector.json" experiments/task-inference/runs/detector.json
python3 -B experiments/task-inference/grade.py controls
for answer in experiments/task-inference/runs/*.json; do
  python3 -B experiments/task-inference/grade.py "$answer"
done
```

## Follow-up checks

After scoring, the reviewer found that quoted separators, directory changes, a
here document, runner flags and a prohibition could mislead the reader. We added
[negative controls](../../packages/task-runner/tests/test_discover.py) and
narrowed recognition. The original scores above remain frozen.

In a separate replay we supplied a reviewed binding for case d. The initial
wrapper resolved for both callers. Changing it to print text made the reader
reject the stale digest. On Seikika before wiring the new tasks, only Clippy
had a shared terminal name. The existing npm lint task was local.

On Seikika the three shared tasks were `mise:check:scripts-types`, `mise:lint:scripts`
and `mise:lint:rust`. The [enrolled baseline](../../.seikika/adoption/results.json)
covers three linted scripts, two checked by TypeScript, one written in TypeScript
and 40 clean root workspace packages. These are selected scopes. The
[consumer test](../../packages/task-runner/tests/test_adoption.py) removes compiler
membership, restores it via an import, ignores a lint target, breaks a caller,
introduces a Clippy warning and damages a config. Run `mise run test:task-runner`
and `mise run check:adoption` in a prepared checkout.
