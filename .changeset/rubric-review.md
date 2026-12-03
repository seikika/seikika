---
"meta-scoring": minor
---

Rubrics are judged once each, and assessments are no longer reviewed. The `rubric-quality` rubric judges every rubric, itself included. It asks whether each criterion needs judgement at all (no rule, scanner or other criterion already settles it), whether two assessors would agree, whether the criteria cover the subject's known risks, whether a criterion that always passes is earned, whether the rubric judges the coarsest useful subject, and whether its assessments go stale exactly when what they read changes. The `review-rubric` scorecard rates each rubric: no open finding is bronze, a current assessment is silver, and a clean, cited one with no doubts is gold. It advises and does not gate. `assessment-quality` and `review-assessment` are removed. `reviewScope` now also selects rubrics, so a scope that reads a field only rules or scorecards have (such as `entity.scorecard`) should guard it with `has()`.
