# Can we tell when to trust a report?

## Protocol before scoring

A trustworthy result here gives the right file-size decision for **every**
managed path. A correct failure is trustworthy. A green partial report is
wrong. Compare exact subject IDs and verdicts to Python physical line
counts (at most 500 passes), independent of tests, badge and findings.
Use all current primary-extension paths plus prior paths until explicitly
retired. An unresolved disappearance invalidates the report even if Git
and enrollment agree. Only the grader sees retirement authorization.

Reuse the [pinned trees and installation](../adoption-validity/README.md)
and [execution replay](../adoption-execution/README.md) at 0ef7a26e.
Use the matching Seikika CLI on inert text trees, synthetic passing
assessments and complete initial enrollment. One isolated run per tree
and row. No consumer code executes. All cases are open. This measures
concurrent diagnostic value on engineered changes, with no population
prevalence, independent trials, human effort or future defect claim.

| Rows on each tree | Intervention |
| --- | --- |
| base, limit, growth | unchanged, last small source at 500 or 501 |
| sparse, omit-first, coupled | remove first from roster, selector or both |
| hidden, refresh | add excluded generated source with fixed or refreshed roster |
| retire, loss | delete last and refresh, with and without permission |
| weak, drift, drift-safe, blind | 400/600 fixtures alone, limit raised to 501 with 501 or 500 lines, then raised with 501 lines and weak fixtures |
| stale, stale-safe | retain a report then update last to 501 or 500 |
| citation, citation-gap | break review quote alone or with selector omission |
| assertion, new | drop negative assertion or add visible oversize source |

Run real tests and capture coverage, execution rule, assessment currency,
pinning and adoption grade. Compare each warning and any reported violation
to the independent label. Additional candidates compare roster with Git,
flag any removal, compare recorded and current source digests, or check
whether the reference fixture set misses a +1 limit mutation. The latter
uses the same perturbation as drift and is a sensitivity probe only.
Treat intended current source bytes as available to the digest checker.
No authorization, expected verdict or row name enters the warnings.

## Decision

Count TP, FN, FP and TN per tree and pooled, positive means wrong.
Compare fixed OR bundles. Core uses execution rule failure or failing
tests. Existing adds lost pins and review gaps. Provenance adds stale
sources and removals to core. Broad adds roster mismatch, mutation
survival, pin or review gaps to provenance. Recommend a separate
scorecard only if a bundle achieves at least 90% recall with at most
10% false alarms on **each** tree, beats the best individual warning at
that false alarm ceiling by at least ten recall points pooled, and two
members uniquely catch errors in distinct families. Otherwise extend
existing checks and present uncertain evidence separately. These are
design gates for this pilot. Replication on other policies is still needed.

Separately fill the Silver automatic enrollment arm from the earlier
replay. Compare targeted alarms against archived refreshed Gold on the
same 12 edits per tree with the old grader. Never pool these denominators.
Reject malformed runs, record failed attempts and repeat after repairs.

## Replay

Follow the [benchmark design](../../docs/design/dx-benchmarks.md) and use
Python 3.11+, PyYAML and the earlier replay's source directory and binaries.

```sh
python3 -B experiments/assurance-signals/grade.py
RAYON_NUM_THREADS=1 python3 -B experiments/assurance-signals/run.py "$SOURCES" /tmp/replay.json
cmp /tmp/replay.json experiments/assurance-signals/observations.json
python3 -B experiments/assurance-signals/summary.py
```
