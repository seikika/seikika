---
"meta-scoring": minor
---

Rubrics are reviewed like rules. The `rubric-quality` rubric asks whether a rubric lets assessors agree: answerable questions, one per criterion, guidance that draws the line, examples that calibrate, the risks covered, a criterion that can fail, and no redundancy. The `review-rubric` scorecard rates each rubric on those reviews: no open finding is bronze, a current review is silver, and a clean, cited one is gold. It advises and does not gate. `reviewScope` now also selects rubrics, so a scope that reads a field only rules or scorecards have (such as `entity.scorecard`) should guard it with `has()`.
