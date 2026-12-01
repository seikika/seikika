# Assessment renewal after a shared change

This experiment addresses [issue #275](https://github.com/seikika/seikika/issues/275) using the implementation in [PR #282](https://github.com/seikika/seikika/pull/282) at commit `ada6aa35f44a963a2fa9e8ee0bb95ed2d9de35da`. It tests an opt-in rubric in an isolated portal. The repository's actual security standards continue to use their published declarations.

- [Historical replay and archive verification](replay/README.md)
- [Independent source judgment](BLIND-REVIEW.md)
- [Held-out comparison and preregistered decision rule](benchmark/README.md)

## What the security replay established

The archive's 17 briefs represented 12 distinct subject fingerprints under one rubric. A change to a shared test file alone reproduced the earlier deployment fingerprint. The citation edit helped a reviewer locate an assertion. A separate review uncovered a genuine gap between the status the handler returned and the status the test should require. Concurrent edits to two verdict files accounted for another round of work. Historical timestamps supplied no measure of active review time.

Opting all four contracts into the draft lifecycle initially made all 12 legacy judgments due. After migration, a change to just one criterion's guidance reopened four rows and preserved eight. But changing the shared test file still reopened nine rows on three contracts. Once all nine rows were renewed, the criterion-level check passed while the aggregate scorecard continued to fail on those three subjects. Both agreed after the reviewed aggregate headers were updated. Replacing content-sensitive evidence with a list of paths incorrectly kept the oracle judgment current when an assertion at the same path was weakened. [Pilot cases, commands, and receipts](pilot.md)

**Decision for the four security contracts.** Keep the aggregate content hash. The experiment found no narrower field that covers the relevant assertions, their shared helpers, and the inputs needed to exercise them. Criterion-level renewal demonstrably helps with rubric wording changes. Adopting it for these contracts also requires an explicit policy for the aggregate receipt.

## Held-out reviewer comparison

Fifteen fresh reviewers inspected three changes to a decision-ID utility, with five reviewers per arm. The whole-subject and per-criterion arms used the same #282 CLI binary. One change weakened an exact-output assertion while leaving CI green. The other substantive change reversed an ordering guarantee. Each reviewer made six decisions.

| Evidence available | Minimum characters | Median | Maximum |
| --- | ---: | ---: | ---: |
| Git checklist and CI | 2,685 | 2,685 | 6,573 |
| Seikika with whole-subject evidence | 3,849 | 3,849 | 15,501 |
| Seikika with criterion-specific evidence | 3,861 | 3,861 | 7,739 |

Criterion-specific evidence required 12 more characters at the median, an increase of 0.31%. Its maximum was lower. The two-sided exact permutation test returned `p = 0.047619` for the two Seikika arms. Statistical separation alone cannot meet the preregistered threshold of a 20% median reduction. The checklist was a descriptive comparison. The task used one utility, supplied hand-built evidence fields and a bounded interface. Human authoring time, actual persisted verdict edits and CI queue time were unavailable. Measured characters are the evidence payload the reviewer received.

**Decision.** The pilot missed its adoption threshold. This experiment therefore closes with the replay, independent judgments and measurements. It establishes no need for a new historical-diff command. A narrow follow-up can resolve the disagreement between the maintainer scorecard and the criterion-level check before anyone enables this policy for the four security contracts.

The #282 merge commit `7d94674ca036dca502eb55485e90aa558b46e504` and the tested PR head share Git tree `e9860c5da46d6cb9f0465625287a44b75fd24ff4`. A replay from the merge checkout reproduced the published pilot summary byte for byte. [Benchmark results and raw reviewer evidence](benchmark/RESULTS.md) · [Independent adjudication](ADJUDICATION.md)

For a fresh checkout, fetch the archived PR head with `git fetch origin refs/pull/282/head` before regenerating the held-out fixture. The generator reads the pinned commit by its full SHA. The adjudication command in the benchmark results can be run directly against the supplied ZIP without rebuilding the CLI.
