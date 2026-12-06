# A fresh agent triages the GitLab fleet report

One fresh agent classified all three projects in the example's exported scorecard correctly. It assigned the unreadable project to retry and repaired the invalid project's job. The handoff passed all four checks on the first submission. The task supplied the desired shell command, so this result measures report interpretation and application of a specified repair.

| Check | Observed submission |
|---|---|
| Inventory | Included projects 101, 102 and 103 |
| Classification | Healthy, invalid and unknown respectively |
| Retry | Project 103 only |
| Repair | Preserved project 102's single `test` job and changed its non-string `script` to `echo checked` |

[Exact agent input](packet.txt) · [Unedited reply](answer.json) · [Grader output](result.json) · [Fleet audit example](../../examples/gitlab-fleet-ci/)

## Replay the result

From the Seikika checkout with its CLI build on PATH, Python 3 and PyYAML installed, run these commands. The first command renders the three-project fixture. The second checks the independent controls. The third grades the recorded reply and exits successfully when every condition passes.

```sh
seikika report examples/gitlab-fleet-ci --fixtures -o json
python3 experiments/gitlab-fleet-ci/grade.py | diff - experiments/gitlab-fleet-ci/controls.json
python3 experiments/gitlab-fleet-ci/grade.py experiments/gitlab-fleet-ci/answer.json
```

## What the trial established

On 2026-11-30 one isolated Codex agent received the full JSON report, original failing YAML and assignment in a single prompt. It used zero tools and returned a single answer. The projects and scanner responses came from the example's fixtures. There was no comparison arm or throughput measurement. The [registered protocol](PROTOCOL.md) and [proposal](proposals.json) specify the inference and threshold.

During setup the Markdown summary showed the same level, `none`, for the invalid project and the project awaiting evidence. The JSON report exposed their distinct rule outcomes under `scores.ci-config`, so we froze that format before launch. The campaign summary counted one of three ready. Its totals alone cannot tell an operator which owner has a confirmed defect.

A separate reviewer replayed all six controls and tried unseen inputs. An extra field was accepted and a numeric replacement file crashed the first grader. We corrected both before launch. The reviewer then confirmed the saved report matched CLI output byte for byte, validated its classifications against the source fixture, and checked a valid one-item script array, an extra field, a non-string replacement and a missing retry. The saved [control receipt](controls.json) records expected positive and negative outcomes. The benchmark-authoring recipe reached `challenged` with zero findings.

[Benchmark authoring guidance](../../docs/design/benchmark-authoring.md)
