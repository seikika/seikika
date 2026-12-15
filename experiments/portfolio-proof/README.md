# A missed practice can look like missing engineering

The linked detector missed **7 of 21** independently confirmed test or analysis entry points on the holdout. It failed the registered 90% recall target. Use this report to discover examples. Do not use a missing signal to rank or penalize maintainers.

| Split | Direct | Linked | Unsupported positives |
| --- | ---: | ---: | ---: |
| Calibration | 11/22 | 11/22 | 0 |
| Holdout | 13/21 | 14/21 | 0 |

All 14 linked positive predictions in the holdout agreed at the project-practice level. That small denominator cannot establish 98% precision in the population. Neither scanner issued a negative verdict. Incorrect-failure rate is undefined. Unknown on a verified practice counts against recall.

## Protocol

This is a deterministic detector calibration, not a comparison of agent productivity. See the [benchmark design](../../docs/design/benchmark-authoring.md), registered [plan](proposals.json), [independent claim-fit review](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/portfolio-proof.yaml) and [sample](sample.json). The original field guide had already seen these repositories. The holdout reserved the independent judgments. No detector was changed between scoring the two splits.

Select six unique projects per root marker in JavaScript, Python, Rust and Go order, sorting by SHA-256 of language key plus decimal GitHub ID, selecting graduated, incubating, two sandbox, archived, sandbox where available, then filling from remaining projects. Alternate entries between calibration and holdout. The sample includes archived and mixed-language projects. It is deliberately small and not representative.

Four fresh reviewers received only the assigned language, public pinned source material and the practice definitions, one per language. Each had one pass and an eight-minute budget. They could follow more source links with GitHub. No reviewer saw Seikika predictions. The coordinator knew the earlier aggregate findings. This is single-reviewer reference evidence. The judgments have not been independently replicated. Agents can miss commands, especially in delegated builds. See [the actual citations](judgments.json).

Run from a checkout with the frozen commit available, Python 3.12, PyYAML 6.0.3 and Seikika 0.12.1 on PATH.

```sh
cd experiments/portfolio-proof
python3 grade.py controls | diff - receipt.json
python3 replay.py predict
python3 replay.py | diff - results.json
```

Two clean archived builds of 115c03afe77d40df3a95dc84fb642b58974c50e8 produced the same prediction digest, `539a3404afedf2c861b81d8ab71f8c8a095153193b183ebf630834eb1baea9ce`. The saved predictions permit offline scoring even without git history.

## What to improve

The grader tests whether a practice exists. It cannot establish that a detector found the same command or that the software passed the check. For example, the direct detector missed TUF's tox tasks and Rust Just recipes in calibration. The holdout includes a Just wrapper in youki and pre-commit hooks in HolmesGPT. Further tuning on these projects is exploratory. Register fresh unseen judgments for any subsequent accuracy claim. Treat high disagreement as a reason to collect producer evidence and support corrections before enabling a gate.
