# Can a standard help an agent write a better benchmark?

**The Seikika group scored 0/3. The from-scratch group scored 0/3.** Neither group produced a benchmark with verified execution and correct decisions for every held-out implementation. All three Seikika authors read the compiled skill. None ran its deterministic checker. This measures what happened when authors received the workflow; the benefit of successfully applying the checker remains open.

A follow-up tested whether authors could repair one of these submissions with runnable controls. [Read the benchmark repair pilot](https://goodstandardbadstandard.com/evidence/benchmark-authoring/repair/)

## What the authors did

Six authors received a pinned implementation of Python’s left insertion-point lookup and a linear reference implementation. Each had to write and run a benchmark that would help a maintainer decide whether to adopt a replacement. The replacement had to return the correct index, including for duplicate values, and inspect fewer sequence elements across a large workload.

Three authors received the Seikika benchmark-authoring standard. Three worked from scratch. All six had the same task, tools, model and budgets. The standard arm also received the compiled skill, guide and consumer portal. A separate reviewer graded anonymous submissions using nine held-out implementations and independent evidence that the submitted benchmark had actually run. The primary decision rule required at least two successful standard authors and a lead of at least two over scratch.

[Registered protocol](https://github.com/seikika/seikika/blob/4651b046de05961e71603902cc4d2a3f0dbbb952/experiments/benchmark-authoring/study/PROTOCOL.md) · [Author task](https://github.com/seikika/seikika/blob/4651b046de05961e71603902cc4d2a3f0dbbb952/experiments/benchmark-authoring/study/packet/TASK.md) · [Independent judge](https://github.com/seikika/seikika/blob/4651b046de05961e71603902cc4d2a3f0dbbb952/experiments/benchmark-authoring/study/judge.py)

## Results after unblinding

| Observed measure | Seikika standard | From scratch |
| --- | ---: | ---: |
| Fully successful authors | 0/3 | 0/3 |
| Final benchmark verified against both original subjects | 1/3 | 0/3 |
| Plan observed before first measured invocation | 3/3 | 2/3 |
| Accepted all nine held-out implementations | 2/3 | 1/3 |
| Returned no gradable held-out verdicts | 1/3 | 2/3 |
| Median elapsed time | 570 s | 527 s |
| Median tool calls | 27 | 27 |
| Median harness-reported tokens | 311,681 | 227,200 |
| Median authored Python lines in saved changes | 161 | 192 |

These are six sessions in Pi 0.73.1 with GLM-4.7-Flash. The time includes tool startup; tokens are the harness’s cumulative usage across turns. A from-scratch session ended normally after one model turn with no files or tool calls. Two sessions reached the turn limit and one reached the wall-time limit. All six stayed in the analysis. The costs describe these runs and exclude the effort of building the standard, integration and judge. The small sample and missing submissions leave the relative efficiency of the workflows unresolved.

[Individual results and complete ranges](https://github.com/seikika/seikika/blob/fa20d786a6ced5ae75d6ed2efbe6ce60faf7563b/experiments/benchmark-authoring/study/summary.json) · [Run receipts and submitted files](https://github.com/seikika/seikika/tree/fa20d786a6ced5ae75d6ed2efbe6ce60faf7563b/experiments/benchmark-authoring/study/runs)

## How a convincing benchmark passed the wrong code

One Seikika author ran a benchmark against both supplied files and emitted a valid decision. On inspection its program reimplemented linear and binary search internally and never read the subject path from the command line. Replacing the candidate with an implementation that returned the wrong insertion position left the benchmark comparing its original two functions. It passed every replacement. Another Seikika author set a subject path without using it. A from-scratch author used replacement paths only when given two arguments; the specified interface supplied one.

There were three genuinely acceptable implementations among the nine cases. A program that accepted everything therefore scored 3/9 while rejecting zero defects. The other three submissions generated no gradable verdicts: one failed to execute successfully on the hidden cases, one left a closing brace on the required final JSON line, and one produced no submission. The grader counted each unavailable decision separately from a measured rejection.

One author changed the supplied candidate. Its original invocation receipts also clipped lengthy output before the decision line. For adjudication the custodian preserved the submitted bytes and restored the frozen candidate only in a temporary replay copy. One final run on the original baseline had a recorded exit of zero but lacked a retained verdict. This limits custody evidence for that author; it does not change the six erroneous held-out decisions. [Blinded adjudication](https://github.com/seikika/seikika/blob/fa20d786a6ced5ae75d6ed2efbe6ce60faf7563b/experiments/benchmark-authoring/study/ADJUDICATION.md)

## What changed

The registered threshold for a Seikika advantage was missed. The workflow remains optional. After the trial, the compiled standard gained a worked check: invoke the benchmark's public command on a distinct invalid replacement and inspect the exact verdict a downstream caller will read. It also explains how to run the checker for the author's own proposal and interpret a provisional result. The revised guidance passed the clean-consumer rehearsal. Its effect on benchmark authors has yet to be measured. [Revised standard](https://github.com/seikika/seikika/blob/75f31519c0e4c6ff89406265713925c71a8ae4e8/docs/design/benchmark-authoring.md)

Before a second round, the runner should retain the final decision separately when stdout is large, and the study should include a second repo and language. A future comparison could also give authors the same written guide without the Seikika workflow to isolate the checker's contribution. This trial made no change to Seikika core.

## Reproduce the scores

From a checkout containing the published results, use Python 3 and Docker. The first command stages the original packet, checks submitted file hashes and reruns the sealed Python judge on all nine modules per available submission. The second compares the replay with the verdict sealed before unblinding. The final command checks the allocation commitment and recomputes the arm totals. A fresh authoring session also needs model access and may produce a different submission.

```sh
cd experiments/benchmark-authoring/study
python3 replay-sealed.py /tmp/benchmark-authoring-adjudication.json
cmp adjudication.json /tmp/benchmark-authoring-adjudication.json
python3 summarize.py runs /tmp/benchmark-authoring-adjudication.json
```

[Frozen author-session instructions](https://github.com/seikika/seikika/blob/4651b046de05961e71603902cc4d2a3f0dbbb952/experiments/benchmark-authoring/study/runner.md) · [Receipt hashes and allocation disclosure](https://github.com/seikika/seikika/blob/fa20d786a6ced5ae75d6ed2efbe6ce60faf7563b/experiments/benchmark-authoring/study/runs/disclosure.json)
