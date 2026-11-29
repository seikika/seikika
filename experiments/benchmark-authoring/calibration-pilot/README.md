# Can an author repair a benchmark that approves broken code?

**Both authors repaired the benchmark.** One ran a standalone Python check. The other used Seikika to find the applicable standard and ran the same check. Each repaired benchmark accepted both qualifying alternatives and rejected all four faulty or inefficient alternatives in independent review.

| Replayed decision | Starting benchmark | Direct command | Seikika workflow |
| --- | ---: | ---: | ---: |
| Public practice cases correct | 1/3 | 3/3 | 3/3 |
| Original linear scan rejected and supplied candidate accepted | — | 2/2 | 2/2 |
| Unseen qualifying alternatives accepted | — | 2/2 | 2/2 |
| Unseen faulty or inefficient alternatives rejected | — | 4/4 | 4/4 |

The dashes mark measurements omitted from this pilot's starting scorecard. The earlier from-scratch authoring study remains **0/3 in each arm**. These two fresh authors had a different task. They started with a runnable benchmark, explicit instructions to calibrate, and three practice implementations. [Original study](https://goodstandardbadstandard.com/evidence/benchmark-authoring/study/)

## What the check caught

The starting benchmark measured its own search code even when given a different implementation. The public check substituted a linear scan, then an implementation that could return the wrong position for duplicate values. The benchmark approved both. Each author saw those two false approvals, repaired the benchmark to exercise the supplied module, and saved a new receipt. The runner records expected and actual verdicts, exit status and the benchmark's SHA-256. A timeout, process failure or missing final decision cannot earn rejection credit.

The independent reviewer froze six other implementations before the authors began. They included a correct galloping search and a search that checks whether the whole input is sorted before it starts. The second search returns the right position but spends too many reads inspecting the input. Both final benchmarks distinguished them. The machine-readable scorecard includes all six cases, their expected and observed decisions, the oracle's correctness witnesses and read counts, both submitted benchmark hashes and the frozen reviewer hash. [Download scorecard JSON](https://goodstandardbadstandard.com/evidence/benchmark-authoring/repair.json)

## What Seikika added

The Seikika author used preflight with the proposal ID to find the standard and its three review criteria. Looking up the benchmark or proposal by file path missed that assignment. The author ran the proposal's Python command and the compiled skill check. The latter reported the two false approvals on the starter and reached the challenged level after repair. With an optional source hash binding, changing the benchmark invalidates that receipt until the author reruns it. The direct author reached the same independent result using Python alone.

After the pilot, we added the registered command to preflight’s observed evidence for a failing grader check. A clean-consumer test verifies that lookup. The two author sessions predate that change.

File timestamps put the first saved practice receipt 36 seconds after packet preparation for the direct author and 61 seconds for the Seikika author. The final reports appeared at 91 and 134 seconds respectively. These intervals include dispatch and scheduling. Model token and billing telemetry were unavailable.

Seikika grades the pilot itself **silver**. Its method rule requires at least three fresh runs per arm for a comparative agent benchmark. This pilot registered one. [Benchmark authoring standard](https://github.com/seikika/seikika/blob/main/docs/design/benchmark-authoring.md) · [DX benchmark method](https://github.com/seikika/seikika/blob/main/docs/design/dx-benchmarks.md)

One author per arm, working on the same host in separate directories, supports a conclusion about these two repairs. Both received the command or directions for finding it. This comparison cannot establish spontaneous discovery, a speed advantage, or the effect of calibration alone. Subject executions are replayable. Author reasoning and session duration are not deterministic. [Registered protocol](https://github.com/seikika/seikika/blob/d8cf394f/experiments/benchmark-authoring/calibration-pilot/PROTOCOL.md) · [Independent review](https://github.com/seikika/seikika/blob/main/experiments/benchmark-authoring/calibration-pilot/REVIEW.md)

## Try the check

From the root of a Seikika checkout with Python 3.12+, run the following. The first command should exit **1** and print the two false approvals. The second independently reruns the archived and repaired Python benchmarks and exits **0** when all published results match. The standalone commands run on Linux with Python's standard library.

```sh
python3 experiments/benchmark-authoring/calibration-pilot/calibrate.py experiments/benchmark-authoring/study/runs/submissions/author-198fc70c
python3 experiments/benchmark-authoring/calibration-pilot/replay.py --check
```

To prepare a new repair directory, run the following from the source checkout. Choose an unused directory. The Seikika packet also requires the built CLI and its runner and workspace connectors together in target/debug. To recreate the exact instructions used by the two authors, stage their packets from d8cf394f. The independent cases are public now.

```sh
python3 experiments/benchmark-authoring/calibration-pilot/prepare.py direct /tmp/lookup-direct
python3 experiments/benchmark-authoring/calibration-pilot/prepare.py seikika /tmp/lookup-standard
```

[Submitted plans, reports, benchmarks and native receipts](https://github.com/seikika/seikika/tree/main/experiments/benchmark-authoring/calibration-pilot/submissions)
