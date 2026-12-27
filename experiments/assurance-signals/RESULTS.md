# Extend existing checks before adding a scorecard

**Execution gaps were the most precise warning.** All 12 reports they
flagged were wrong, but they missed another 24 wrong reports. Those 24
still showed Gold. None of the combinations met the [registered target](README.md)
of 90% detection with at most 10% false alarms on every tree.

We compared every managed file with an independent decision at 500 lines.
A correct violation counts as a correct result. Every report contained
some violation. Treating that as evidence of an unreliable report would
flag every correct result too.

## Which warnings helped?

The same 36 wrong and 44 correct reports underlie each row. Recall is
the share of wrong reports caught. False alarm rate is the share of
correct reports flagged. Precision is the share of flagged reports that
were wrong in this engineered sample.

| Warning | Caught | Missed | False alarms | Correctly clear | Recall | False alarm rate | Precision |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Any violation | 36 | 0 | 44 | 0 | 100% | 100% | 45% |
| Below Gold | 12 | 24 | 4 | 40 | 33% | 9% | 75% |
| Execution gap | 12 | 24 | 0 | 44 | 33% | 0% | 100% |
| Incomplete coverage | 12 | 24 | 0 | 44 | 33% | 0% | 100% |
| Failing fixture test | 4 | 32 | 4 | 40 | 11% | 9% | 50% |
| Missing outcome pin | 4 | 32 | 8 | 36 | 11% | 18% | 33% |
| Review gap | 4 | 32 | 4 | 40 | 11% | 9% | 50% |
| Changed source digest | 4 | 32 | 4 | 40 | 11% | 9% | 50% |
| Roster differs from Git | 8 | 28 | 8 | 36 | 22% | 18% | 50% |
| Removed path | 4 | 32 | 4 | 40 | 11% | 9% | 50% |
| Surviving mutation | 4 | 32 | 8 | 36 | 11% | 18% | 33% |
| Core (execution or test) | 16 | 20 | 4 | 40 | 44% | 9% | 80% |
| Existing (core, pin, review) | 16 | 20 | 12 | 32 | 44% | 27% | 57% |
| Provenance (core, digest, removal) | 24 | 12 | 12 | 32 | 67% | 27% | 67% |
| Broad (all assurance warnings) | 36 | 0 | 32 | 12 | 100% | 73% | 53% |

Ky, anyhow, ripgrep and node-rs gave identical counts in every row.
Divide counts by four for each repository. Core gained 11.1 recall
points over execution alone. Both signals contributed unique detections.
Digest, Git, removal and mutation checks were experimental probes.

## Why changing weights cannot fix this sample

A [post-run analysis](ceiling.py) grouped all reports by their complete
vector of binary warnings. Six of nine wrong reports per tree shared
their vector with at least one correct report.

| Same warnings | Correct | Wrong |
| --- | --- | --- |
| Roster mismatch | sparse roster or visible new file | selector and roster both omit a file, or hidden new file |
| Path removed | approved retirement | unexplained disappearance |
| Mutant survived | weak fixtures alone | weak fixtures and wrong decision at 501 |
| Fixture failure and pin gap | changed policy with no affected files | same policy with a 501-line file |
| Digest changed | edit preserves pass | edit flips pass to fail |

Even choosing the best subset of warning patterns after seeing the
answers catches only four of nine errors per tree with at most one
false alarm. This upper bound applies to deterministic functions of
these binary inputs on this panel. More detailed evidence could separate
some pairs. The two deletions produced identical saved observations
apart from authorization itself.

## What to change next

1. Extend [execution coverage](../../packages/repo-adoption/fragments/adoption.yaml)
   to compare independently discovered paths with actual decisions.
   Distinguish unenrolled but scored files from missing decisions.
   Retain explicit retirement or rename evidence.
2. Extend [rule checks](../../packages/meta-scoring/fragments/catalog.yaml)
   with boundary probes where the policy declares a threshold. Both
   400/600 and 500/501 pinned both outcomes at 500. Only the latter
   caught a one-line relaxation. Keep failing tests actionable even
   when today's files happen to be unaffected.
3. Request a rerun when inputs change. Keep citation integrity and fixture
   quality visible separately. A broken citation added no unique detections
   here. This trial measured synthetic quote validity only.

Silver with automatic refresh caught **28/28 faults** with **0/20 clean
alerts**. All 48 targeted alarms agreed with archived refreshed Gold.
That comparison measures the [earlier edit task](../adoption-execution/RESULTS.md).
The deletion pair here explains why that success cannot establish scope
authorization.

## Evidence and limits

The [protocol](README.md) and [review](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/assurance-signals.yaml)
were frozen at f68dae664af640516aa8f0e28cd54768f98f7104. One complete
scored run took 7m02s on Linux with Seikika 0.19.0. No scored attempts
failed. Follow the [source preparation instructions](../adoption-execution/RESULTS.md)
and protocol for fresh data. Regrade the [saved panel](observations.json)
from the repository root with Python 3.11 or later.

```sh
python3 -B experiments/assurance-signals/grade.py | cmp - experiments/assurance-signals/controls.json
python3 -B experiments/assurance-signals/summary.py
python3 -B experiments/assurance-signals/ceiling.py
```

See the [independent audit](ADJUDICATION.md). The same designed cases
repeat on four pinned trees spanning 269 original paths. The mutation
matches the injected defect. Only one file-size policy and two primary
extensions were tested. Scope authorization is a chosen contract.
These rates measure concurrent diagnosis under those conditions.
Prospective validation needs unseen failures, other policies and real
review histories before assigning general trust levels.
