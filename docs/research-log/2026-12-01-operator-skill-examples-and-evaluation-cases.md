---
date: 2026-12-01
pr: 302
commit: 8979689de3
---

# Operator skill examples and evaluation cases

The five skills targeted by `skill-silver` now include concrete commands and three task-specific
evaluation cases apiece (ported from #254). From this checkout, every documented command ran:
`seikika validate examples/reference-portal` reported 0 errors, `seikika test examples/reference-portal`
passed 23 assertions and the OpenFGA tests (3/3 tests, 16/16 checks, 3/3 list-object cases),
`fga model test` (CLI 0.8.2, OpenFGA 1.22.1) passed the same model tests, a local plan against the
unchanged manifest reported "No changes", and the `has-tests` rule brief returned its rubric. All
52 operator skills passed `skills-ref validate`. The 15 evaluation cases are authored fixtures, not
results of paired agent runs; their effectiveness and routing accuracy remain unmeasured.
