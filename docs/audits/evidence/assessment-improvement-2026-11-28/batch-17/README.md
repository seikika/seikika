# Meets campaign batch 17

The [20 subjects](cohort.txt) cover thirteen repairs to original standards assessments and seven evidence requests. They started at zero passing and the campaign at 282 of 375.

## Assessment and repair

The original assessments now describe the current link, instruction, benchmark and review checks. The crate schema now describes exactly which paths enter its review hash. Two independent reviews gained reproducible lint evidence and the first report reached 284 of 375. A checksum-verified v0.2.1 CLI served the published Prometheus surface, which made the older operator assessment's source-build claim a repair. [Reproductions](reproductions.md)

## Retrospective

One live collection returned all 20 current review briefs and thirteen original briefs in 20.142 seconds. The manifest only exposes aggregate elapsed time. This leaves connector cost, queue work and evidence preparation combined when comparing the new loop with the earlier separate collections. Record phase times in the run manifest and replay the exact cohort. Preserve the output digest and require the phase sum to agree with the elapsed total within integer rounding.

## Framework change and replay

The queue's 62,327 bytes and output digest matched exactly before and after instrumentation. In the measured replay, setup and collection took 16.453 seconds, derivation 1.781, checking 0.339, rendering 0.001, and manifest preparation 0.529. The total was 19.105 seconds. Setup and collection accounted for 86% of this run. The benchmark design retains these timings for tool diagnosis and compares total wall time with a common harness clock.

The cohort finished at **2 of 20**, with **284 of 375** passing and all 282 prior passes retained. The [cohort outcomes](outcomes.csv) retain thirteen independent handoffs, four evidence requests, and the operator-stage repair. The ratchet, 173 self-portal assertions, CLI tests, Clippy and CLI fingerprint check passed. Live campaign verification skipped the runner and GitHub Actions connectors.
