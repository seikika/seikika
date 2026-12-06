---
date: 2026-11-22
commit: 9a30cf70a9
---

# Results-spec prior art

Read from clones: SARIF 2.1.0's schema (`result.kind`: pass, fail, review, open, notApplicable, informational; `baselineState`: new, unchanged, updated, absent), reviewdog's rdjson proto, Code Climate's issue SPEC (last changed 2020), OpenSSF Scorecard (probe outcomes True, False, NotAvailable, Error, NotSupported; a conformance mode that writes Gemara Evaluation Logs), Gemara v0.17.0-dev (CUE; results Not Run, Passed, Failed, Needs Review, Not Applicable, Unknown; confidence levels; evidence with sources), in-toto attestation v1 (Statement, test-result and VSA predicates), Backstage Tech Insights (an in-process TypeScript API: `FactSchema`, `TechInsightFact`, json-rules-engine checks), and microsoft/apm (OpenAPM v0.1: numbered requirements, conformance classes, a generated conformance statement with an honesty contract). npm resolved `@backstage/create-app` 0.9.4 and the Tech Insights backend 3.1.0. **Not run:** `npx @backstage/create-app`, which the session's permission policy refused (it downloads and runs code), so the Backstage arm's feasibility is unmeasured.
