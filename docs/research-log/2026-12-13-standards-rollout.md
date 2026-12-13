---
date: 2026-12-13
---

# Can a maintainer trace an internal standard to its evidence?

Every published guide had a route to current maintainer policy, and every compiled scorecard linked back to related reading. The [handbook](../../standards/README.md) identifies historical trial decisions separately. A topic link cannot transfer a threshold, an exception or an approval.

## Inventory and checks

| Question | Observation at rollout | Reproduce from the repository root |
| --- | --- | --- |
| Does the handbook cover the known obligations? | 86 foundation entries, 9 product clauses and 6 additional handbook obligations. The 101 guides use 62 evidence contracts across 18 chapters. | Run `make -C verification handbook`. The tests compare source files and the independent inventory, including the seven original pilot guides. One pilot is also a product clause. |
| Can each requirement change the result? | All 303 worked cases agreed with their decisions. For each of 323 comparisons the test also changed one observation to fail and separately removed it to require an unknown. | Inspect [the behavior test](../../verification/guide/test_guide.py). The listing-only restore producer still passes a stale copy through a naive check and fails the independent oracle. |
| Can a maintainer find local exceptions to the architecture? | The main portal alone missed the authoring, commit and release workflows. The latter two use scorecards without a track. Eight portal configurations produced 88 scorecard placements and 425 rule placements. Counting shared names once gives 83 scorecards, 387 scorecard and rule pairs, 14 rubrics and 62 rubric criteria. The main portal also declares 12 campaigns. | Run `python3 -B verification/guide portal --out /tmp/policy-library`. Count within each portal first. The comparison snapshot is input data. Local references to other documents and anchors are checked during publication. External links were outside this test. |
| Can readers follow the connection? | All 101 guides had related policy. Each of 190 reading links appeared in both directions. Keyboard navigation from function complexity to the maintainer crate card and back worked at 390 and 1280 CSS pixels. The print export included 101 verification histories. | Follow the [linked edition walkthrough](../../standards/README.md#read-the-linked-edition-offline). The automated reading check exercises the standalone guide against JSON. The linked round trip was an additional browser check. |
| Does evidence survive publication? | The full product run verified eight measured behaviors and the reading check again through the saved ledger. A separate replay of controlled backups preserved success, failure and missing evidence. | Follow the [product run](../../verification/product/README.md#inspect-or-replay-a-retained-run). Change a copy of a subject, then rebuild. Its earlier receipt cannot establish a new pass. |

The portal compiler exposed six benchmark-authoring checks with no rationale. The [source](../../.seikika/author-benchmark/authoring.yaml) now explains each risk. All seven scoped tests and 229 main portal tests passed. The root and release-retrospective fixture verdicts were incomplete because the fixture inputs lacked full coverage rosters. Those runs supplied definitions and illustrative outcomes only.

The work reused the repository’s Python, PyYAML, Rust verifier, Seikika CLI, Open Code Review, Node and Playwright tooling for their existing local purposes. Local Chromium and Poppler checked the print output. No service received user data or credentials for the tests. No new project dependency or distribution of tooling was needed.

The [earlier handoff experiment](../../experiments/handbook-study/RESULTS.md) reached a ceiling. This rollout checks coverage, navigation and reproducibility. Whether an unfamiliar maintainer can choose the right rule for a changed case still needs direct observation. The same applies to the editorial quality of the explanations.
