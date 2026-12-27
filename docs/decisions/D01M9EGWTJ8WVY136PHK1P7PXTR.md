---
id: D01M9EGWTJ8WVY136PHK1P7PXTR
decided: 2026-12-09T23:05:55Z
---

# Every maintained programming language needs explicit standards

## Decision Outcome

The repository's detected programming languages are the inventory for
`meta-language/has-standards`. Each file eligible for a profile must have a named
scorecard in the profile or in a dialect that applies to the file. The core's
`Language` records publish the scope, gap count and example paths. The
`meta-scoring` package owns the obligation and lets the operator decide when
to enforce it.

A profile may cover one dialect while leaving other files in the same language
without standards. Collecting coverage from the file resolver preserves that
distinction, including the resolver's existing exclusion and generated-file
policy. Tool discovery helps the operator investigate candidates. Full score
reports and coverage joins provide evidence of enforcement.

Start with the advisory scorecard in the self portal. Operators can opt into the
ratchet, which requires bronze for new programming languages and compares gaps
for existing languages against the baseline.

[Meta-standard and rollout](../design/meta-standards.md#314-language) ·
[Research and pilot](../research-log/2026-12-09-standards-for-every-detected-programming-language.md) ·
[Native file resolution](D01M9CRSW2S96VQCG91H9CDSGZN.md)
