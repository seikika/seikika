---
date: 2026-11-20
commit: 7306984ecb
---

# Agent assessments

**Context:** D79, D80

`seikika describe portal` over three portals: 20 kinds, 190 fields, 9 connectors, 4 rubrics. Nine real assessments by this session's agent (six of rules, a scorecard and a crate; three reviews of those against `assessment-quality`), validated by `seikika assess check`. End-to-end CLI test pushes an assessment into a running server; MCP contract test for `assessment_brief`; `skills-ref validate` on `assess-entity`

**Notes:** `meta-rubric` found a criterion every assessment passed; `meta-assessment` put 6 of 9 assessments below silver for uncited reasons; reviews found an assessment that passed a criterion its own suggestion contradicted. All reviews are self-reviews, so `reproducible` is unsure
