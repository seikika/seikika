---
date: 2026-12-31
---

# What 0.20.0 users rely on, compared with this checkout

**Question.** Do files, commands and settings that worked with the published 0.20.0 still work?

**Method.** The 0.20.0 release archive for Linux (checksum verified) and a build of this checkout ran on the
same small portals. The answers of 0.20.0 are kept under `tests/released/` and compared by tests.

| What | Result |
|---|---|
| Manifest schema and example portals | Nothing removed, retyped or made required. The test now holds those of 0.21.0 |
| A scorecard baseline and an assessment that 0.20.0 wrote | The baseline still matches byte for byte, and the assessment is still current |
| 66 commands with 369 flags and arguments | All exist |
| 51 documented environment variables | All still named in the code. Their meaning was not compared |
| 20 metrics, and the inputs and outputs of four GitHub steps | Unchanged |

**Faults seen in 0.20.0.** A key written twice in a manifest is accepted and the last one wins. A misspelled
`SEIKIKA_` variable is ignored without a warning. A baseline with a level that the scorecard no longer has
loosens the gate.

**Limits.** The portals are small and use few kinds of rules. The first review of a surface, the connector
protocol, was written by the author of the rubric, so it needs a second reader.

The proposals are in [public contracts](../design/public-contracts.md) and the design pages for the
[manifest](../design/manifest-contract.md), [saved files](../design/saved-files-contract.md),
[access models](../design/access-model-language.md) and [operations](../design/operations-contract.md).
