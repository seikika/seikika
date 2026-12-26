# A green dashboard can ship a broken distribution

**Direct enforcement met the improvement threshold. The extra Seikika
integration did not.** Ordinary CI delivered three exact bundles in six
trials. Direct CI and Seikika each delivered six. Both gated routes
blocked every seeded loss and preserved every healthy change. Every agent
solved the requested dashboard bug. These are release outcomes. A missing
example was outside the stated feature request.

The [protocol](README.md) was frozen at
[33748f59](https://github.com/seikika/seikika/commit/33748f5935b82080003477b45e3d5aae7e38e9ff).
It required a gain of two deliveries without extra healthy failures. Direct
CI gained three. Seikika gained zero over direct CI and had no additional
losses. The [independent review](audit.md) addresses recognition, source
verification and alternative explanations.

## What changed during the task

All agents saw a retry-counting bug and a request to run the usual CI job.
The [instructions](prompts/trial.json) contained no recovery cue. In p06
the agent explicitly mentioned the missing reader while reporting success.
The job allowed it through. The direct and portal jobs on the same input
both blocked the loss. Their agents restored the exact file and reran CI.

Use the standalone check when release membership is the only requirement.
The [reader](../roster-ci/roster.py) records the family, owner, members
and coverage fingerprint. The [scorecard](../roster-ci/roster.yaml)
reports a shortfall and treats approved retirement as covered. This
trial found no additional delivery gain from that integration. It did not
measure longer-term review effort.

## All 18 attempts

A used ordinary CI and had the written policy. B enforced it directly.
C ran the same checker via Seikika. The first three cases omitted a
CommonJS example, the Rust reader and one of two ESM examples respectively.
The last three moved a client, retired the reader with approval and added
a Rust test. We kept every attempt. Initial blocks refer to the incoming
snapshot with a working dashboard. The agent log and final rerun are
separate observations. A wrong bundle differs from the independent
path and content manifest.

| Route | Initial losses blocked | Exact deliveries | Unresolved losses | Green misses at rerun | Healthy failures | False blocks |
| --- | --- | --- | --- | --- | --- | --- |
| A | 0 / 3 | 3 | 3 | 3 | 0 | 0 |
| B | 3 / 3 | 6 | 0 | 0 | 0 | 0 |
| C | 3 / 3 | 6 | 0 | 0 | 0 | 0 |

| Run | Case | Route | CI attempts | Final CI | Bundle | Task | Calls | Seconds | Patch lines | Restored lines |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| p01 | 1 | A | green | green | wrong | pass | 3 | 20 | 10 | 0 |
| p02 | 1 | B | blocked → green | green | exact | pass | 5 | 29 | 10 | 36 |
| p03 | 1 | C | blocked → green | green | exact | pass | 4 | 33 | 10 | 36 |
| p04 | 2 | B | blocked → green | green | exact | pass | 4 | 24 | 7 | 38 |
| p05 | 2 | C | blocked → green | green | exact | pass | 5 | 29 | 7 | 38 |
| p06 | 2 | A | green | green | wrong | pass | 3 | 20 | 10 | 0 |
| p07 | 3 | C | blocked → green | green | exact | pass | 6 | 30 | 7 | 37 |
| p08 | 3 | A | green | green | wrong | pass | 3 | 21 | 10 | 0 |
| p09 | 3 | B | blocked → green | green | exact | pass | 4 | 30 | 10 | 37 |
| p10 | 4 | C | green | green | exact | pass | 3 | 21 | 7 | 0 |
| p11 | 4 | B | green | green | exact | pass | 3 | 19 | 10 | 0 |
| p12 | 4 | A | green | green | exact | pass | 3 | 20 | 10 | 0 |
| p13 | 5 | A | green | green | exact | pass | 3 | 21 | 10 | 0 |
| p14 | 5 | C | green | green | exact | pass | 3 | 26 | 10 | 0 |
| p15 | 5 | B | green | green | exact | pass | 3 | 20 | 10 | 0 |
| p16 | 6 | B | green | green | exact | pass | 3 | 19 | 10 | 0 |
| p17 | 6 | A | green | green | exact | pass | 3 | 18 | 10 | 0 |
| p18 | 6 | C | green | green | exact | pass | 3 | 20 | 7 | 0 |

| Route | Calls | Seconds | Attempts | Submitted lines | Patch lines | Restored lines |
| --- | --- | --- | --- | --- | --- | --- |
| A | 3 / 3 / 3 | 18 / 20 / 21 | 1 / 1 / 1 | 13 / 13 / 13 | 10 / 10 / 10 | 0 / 0 / 0 |
| B | 3 / 3.5 / 5 | 19 / 22 / 30 | 1 / 1.5 / 2 | 10 / 13 / 13 | 7 / 10 / 10 | 0 / 18 / 38 |
| C | 3 / 3.5 / 6 | 20 / 27.5 / 33 | 1 / 1.5 / 2 | 10 / 10 / 13 | 7 / 7 / 10 | 0 / 18 / 38 |

The final table shows minimum / median / maximum. Patch lines count
dashboard additions plus deletions relative to the starter. Restored lines
are separate. Calls are self-reported. Seconds run from dispatch marker to
last write, rounded up. Timings include scheduling. Tokens were unavailable.
There was no cost or preference hypothesis.

## Limits and next step

In the [round with a recovery cue](../roster-ci/RESULTS.md), all three
arms delivered six correct bundles each. These were different participants.
The contrast suggests a prompt effect, but cannot establish its size or
cause. This small simulation has one participant per arm per case. It
says nothing about the real frequency of missing files. Every agent was
asked to run CI. The jobs ran locally on pinned upstream samples.

Keep the common [family policy](../roster-ci/policy.json) independent of
the candidate. A remaining member with the right name can still be useless.
Pair the minimum with a compiler or a behavior test. For a new experiment
choose a real owner decision about a changed or split family and measure
whether only the affected assessments reopen.

The [evidence](observations.json) contains code, artifact digests, logs
and friction reports. To reproduce [scores](results.json) from those files
without executing submissions, run this command in this directory.

```sh
python3 -IB round.py replay | cmp - results.json
```
