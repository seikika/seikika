# Does assurance predict resilience to later faults?

## Decision fixed before measurement

An implementation should catch more subsequent defects as its assurance
increases. Keep every baseline implementation correct. Grade a later
escape even when the portal remains green. Never penalize a baseline
warning for appearing on a currently correct report.

Use [the same four pinned trees](../adoption-execution/RESULTS.md) and
[installer](../adoption-validity/run.py) at 1649b083. Exercise file-size
and pattern-count together. Cross four factors independently within
each tree to make sixteen portals. The profile code reads left to right.

- H or F enrolls alternating or all sorted primary-extension Git paths
  in both expected inventories. Both must report complete execution.
- W or E pins both outcomes at 200/800 lines and 0/7 matches or at the
  exact boundaries 500/501 and 0/1. Require both rules to pass pinning.
- S or G uses a synthetic scope reservation or full signoff. Require a
  Silver or Gold adoption result. This tests approval status only.
- A keeps enrollment as installed. D appends new tracked primary paths
  to both rosters before each report. Probe this workflow with a new
  tracked file after baseline measurement on a disposable copy. Require
  membership in both rosters for credit. The benchmark supplies the
  refresh step. No production auto-refresh is assumed.

Verify every baseline primary decision against physical counts and
PROBE_MARK presence. Require passing tests. Save measured enrollment,
fixture values, grades and all predictors. Commit baseline.json before
drawing a 128-bit random seed. The challenge process recreates profiles
without reading their scores to choose mutations. It binds the result
to the baseline digest. No tuning or discarded seeds. Retain failures.

## Comparisons

Predict detections from adoption (Gold), full enrollment, boundary
fixtures, verified refresh, the two-point sum of enrollment and fixtures
(local extensions), and a separate three-point assurance candidate
adding verified refresh to that sum. Approval is a comparator.
Each factor contributes one point. No trained weights. Current execution
status and pinning are constant. Compare each predictor within each
tree and package using concordance over every pair with unequal detection
counts. Award a point for correct order, half for tied prediction and
zero for reversed order. Also publish escapes by level and family.

Recommend a separate cross-cutting scorecard if its concordance is at
least 0.80 and exceeds the strongest individual or local alternative by
at least 0.05 on each tree and package, pooled escape rates strictly
decrease across its levels, and the top level misses at most 20% of
targets with at most 5% clean alerts. Otherwise prefer local extensions
for factors with matched positive detection gains on both packages.
These are pilot design gates. A tie favors fewer moving parts. The test
compares the specified predictors. Identical signals would give identical
predictions wherever they were displayed.

## Challenge contract

Draw once per tree, sharing targets and parameters across profiles.
Start each batch on a fresh copy. Count eight faulty subject decisions
per package plus a clean addition. Retain CLI evidence for each target.

- Exclude four uniformly sampled original IDs without replacement and
  add a tracked maintained file in the excluded generated directory.
  Count each missing ID separately, including the new one.
- On separate copies relax the cutoff by 2–5, introduce a single
  exception 8–25 above the boundary, or invert the rule. Put a new
  violating source at the affected value (one over for inversion).
  The two packages receive corresponding edits together. Verify each
  planted violation unexpectedly passes in the actual report.
- On an unchanged policy add a 500-line clean source with zero matches.

Count only a matching coverage ID, the same rule's failing negative
assertion, or the target's reported failure. Escapes are silent **for
that target** even where a sibling blocks the build. The clean control
uses the same alarm rule. Abort on invalid CLI results. One deterministic
run at the recorded seed. These are clustered tests, not independent
trials. The author knows the fault families. Only paths, names and
magnitudes are held back. No blind author, field prevalence, human
review quality, freshness or real consumer CI claims.

## Reproduce

Use Python 3.11+, PyYAML, Git and matching CLI and connector binaries
as in the earlier replay. Follow the [design](../../docs/design/dx-benchmarks.md).
Use the repo root with SOURCES set to the verified text directory.

```sh
python3 -B experiments/assurance-resilience/grade.py
python3 -B experiments/assurance-resilience/summary.py
study=experiments/assurance-resilience
export RAYON_NUM_THREADS=1
python3 -B "$study/run.py" "$SOURCES" /tmp/base.json
cmp /tmp/base.json "$study/baseline.json"
python3 -B "$study/run.py" "$SOURCES" /tmp/trials.json "$(jq -r .seed "$study/observations.json")"
cmp /tmp/trials.json "$study/observations.json"
```
