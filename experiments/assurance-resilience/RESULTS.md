# Verified refresh predicted fewer misses across both packages

**Extend the existing meta-standards and expose three separate checks.**
Full initial enrollment, boundary fixtures and verified enrollment of
new files each predicted more detections. The combined predictor ranked
implementations better on every tree, but missed the [registered minimum
gain](README.md) on anyhow. Keep adoption approval separate.

This study asks whether **earlier** evidence predicted resilience to
**later** changes. All 64 implementations started with correct decisions,
passing tests, pinned outcomes and complete execution of the declared
inventory. We locked their scores before drawing the challenge seed.
A warning about weak fixtures carried no penalty for a correct baseline.

## How often did an implementation miss a fault?

One point each for full enrollment, fixtures at the decision boundary
and a workflow that enrolled a new probe in both inventories.

| Points | Implementations | Targets caught | Targets missed | Miss rate |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 8 | 52 | 76 | 59.4% |
| 1 | 24 | 216 | 168 | 43.8% |
| 2 | 24 | 276 | 108 | 28.1% |
| 3 | 8 | 112 | 16 | 12.5% |

No clean control triggered an alarm (0/128). The highest level cleared
the 20% miss ceiling, but missed **every isolated exception**. For
example, the anyhow mutant allowed exactly 523 lines or 23 matches.
Neither set of example fixtures exercised those values.

## What added protection?

Each comparison changes one factor, holding the other three and the
challenges fixed. Each side covers 512 faulty target decisions.

| Factor | Detections without | Detections with | Extra detections |
| --- | ---: | ---: | ---: |
| Full initial enrollment | 272 | 384 | 112 |
| Boundary fixtures | 296 | 360 | 64 |
| Verified refresh | 296 | 360 | 64 |
| Synthetic Gold vs Silver approval | 328 | 328 | 0 |

- Full enrollment caught 256/256 dropped original IDs against 144/256
  with alternating enrollment. Both configurations reported complete
  baseline coverage.
- Refresh caught 64/64 hidden additions against 0/64 for fixed lists.
  The benchmark appended new tracked paths. It never removed old IDs.
- Boundary fixtures caught 64/64 relaxed cutoffs against 0/64 for distant
  examples. Both caught every inversion (128/128 combined). Neither
  caught the isolated exceptions (0/128).
- Approval changed no targeted alarms. Synthetic signoff cannot measure
  what an expert would have fixed during a real review.

## Did the extra point improve ranking enough?

Compare pairs with different detection counts within each tree and
package. Correct order earns one, a tied prediction earns half. Both
packages produced the same results, so each row shows two comparisons.

| Tree | Adoption | Full inventory | Boundary | Refresh | Inventory + boundary | All three | Gain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ky | .500 | .727 | .727 | .727 | .864 | 1.000 | +.136 |
| anyhow | .500 | .808 | .615 | .615 | .846 | .885 | +.038 |
| ripgrep | .500 | .727 | .727 | .727 | .864 | 1.000 | +.136 |
| node-rs | .500 | .800 | .640 | .640 | .860 | .920 | +.060 |

Gains use unrounded values. All eight comparisons cleared .80. Six
cleared the required .05 gain. On anyhow, full enrollment bought three
more detections per policy, while refresh and boundary fixtures each
bought one. Equal points obscure that difference. We retained the
original weights and decision rule.

## How sensitive is the result?

In an [exploratory regrade](sensitivity.py) removing just the hidden
addition, the two-point predictor beat the three-point predictor on
every tree. The case mix determines how much refresh matters.

Five omissions shared one batch per implementation. Every omission
batch raised at least one gap despite 176 individual omissions escaping.
Across all 256 faulty batches, 96 had neither a coverage gap nor a test
failure (64 exceptions and 32 relaxations). These counts describe two
feedback channels. They do not establish a consumer's CI exit status.

## Design decision

Extend execution coverage and the adoption checklist with separate
evidence of initial scope and enrollment of new files. Keep authorization
for removals explicit. Extend fixture effectiveness with boundary checks
for declared numeric policies. Next, test independently selected interior
values against a reference rule to expose isolated exceptions.

A separate scorecard could present the same evidence. This comparison
measures predictive value, leaving the user experience of grouping those
checks untested. Revisit placement with new fault families, natural
changes and operator feedback. This run leaves freshness and real review
quality open.

## Audit and reproduction

The [protocol](README.md) and [independent review](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/assurance-resilience.yaml)
were frozen at bfeaedf3. Before scoring, review identified a draft with
two structurally unavoidable misses. We added the crossed refresh
workflow and retained approval as a comparator. No scored run failed.
The [baseline](baseline.json) was committed at 3e315aea before drawing
seed `8f746c188f0f5b2ebfe3862b921797f6`. The [observations](observations.json)
bind that baseline by digest. On Linux with Seikika 0.19.0 baseline
measurement took 5m01s and challenges took 15m38s.

See the [independent audit](ADJUDICATION.md). Use Python 3.11+ from
the checkout root to regrade without executing a consumer.

```sh
python3 -B experiments/assurance-resilience/grade.py | cmp - experiments/assurance-resilience/controls.json
python3 -B experiments/assurance-resilience/summary.py
python3 -B experiments/assurance-resilience/sensitivity.py
```

The 1,024 fault targets repeat common interventions across matched
profiles. File-size and pattern-count use the same edited sources and
analogous thresholds. Only the sampled paths, names and magnitudes were
unseen at freeze. These counts describe this one seeded challenge mix.
They cannot estimate production failure rates.
