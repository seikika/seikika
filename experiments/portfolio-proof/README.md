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

## Follow-up after opening the labels

**Keep the detector advisory.** The original 24 projects now serve as regression cases.
The investigator saw all 48 judgments before changing the implementation. Neither split
can estimate performance on a new population. The [diagnostic](followup.py) reads native
child results at each original GitHub ID, language and commit and reuses the frozen grader.
It includes every task. These numbers are about finding entry points, never test quality.

| Confirmed practices | Original direct | Original linked | Revised |
| --- | ---: | ---: | ---: |
| Calibration | 11/22 | 11/22 | 16/22 |
| Former holdout | 13/21 | 14/21 | 15/21 |
| Combined | 24/43 | 25/43 | 31/43 |

All six changes matched previously confirmed practices. They cover TypeScript analysis
in Backstage, Go tests behind quoted environment assignments in Koordinator, Rust tests
and Clippy in krustlet, and Python tests and analysis in TUF. No unsupported positive was
observed among 31 predictions. Twelve confirmed practices remain unknown. The original
90% recall target is still missed. Incorrect failure rate remains undefined.

Across the full CNCF and Apache inputs, inspection of the changed traces found 19 newly
detected declarations. One KubeVirt detection was withdrawn. A quoted command string
goes to a wrapper and the scanner cannot prove how it is interpreted. A first revision
also lost Kubernetes. Checking the pinned shell script showed an explicit argument vector
following the test runner's separator. A regression test now covers this form.

The operator [reviewed five other declarations](../../examples/cncf-portfolio/reviews.json)
against pinned public sources. These cover dynamic Make includes in Emissary, hooks in
HolmesGPT and executable wrappers in youki. Review details are visible beside automated
results. Adding the reviews earns zero additional automated passes.

After [building both portfolios](../../packages/portfolio/README.md), replay both readings.

```sh
python3 experiments/portfolio-proof/replay.py | diff - experiments/portfolio-proof/results.json
python3 experiments/portfolio-proof/followup.py /tmp/guides/report.json | diff - experiments/portfolio-proof/followup.json
```

The exported facts support offline rescoring. Rechecking extraction requires the corresponding
public source files. The original study did not preserve a public raw source archive.

## Before expanding the scope

Use two separate reviews. Keep the labels, predictions and identity of the producer hidden
during the first. Preserve raw findings, disagreements, exclusions and the final decision.

1. **Judgment and accuracy.** Register fresh projects before collection. Give two reviewers
   the same pinned trees, language and practice definitions. Ask each to cite the actual
   invocation and any delegation chain, including reasons for uncertainty. Resolve disputes
   before opening predictions. Compare against the frozen linked detector and direct inspection.
   Report exact trace agreement separately from project-level agreement and keep unknowns in
   the denominator. Reject a green score based only on a label, configuration or review.
2. **Portability and maintenance.** Give a separate operator the [published kit](../../packages/portfolio/README.md)
   and pinned CLI with no checkout, network or credentials. Ask them to change publisher,
   reproduce all original observations, catch a substituted rule and undo the transfer.
   Inspect the archive for code from the producer. Require unchanged counts and evidence,
   one active source per repository, a distinct issuer and a replayable earlier edition.
   Repeat when the publication schema or collector changes. If a new syntax needs repository
   names in the reader or core, keep it in the package or request a cited declaration.

The first review needs new independent observations. The local transfer exercise models the
second review's mechanics only. The long-lived value is replaying dated facts with pinned
definitions. Refreshing those facts still depends on GitHub APIs, tools and current access.

## Producer change and rollback

The local exercise used the public inputs dated 2026-12-15, Seikika and its workspace
connector 0.12.1, an extracted kit and a fictional `group:example`. The scenarios ran
in separate directories. No upstream repository or published owner was changed.

| Repository | Active publications | Digests changed on transfer | Differences after rollback |
| --- | ---: | ---: | ---: |
| openfga/openfga | 712 | 1 | 0 |
| apache/arrow-go | 8 | 1 | 0 |

Each independent portal validated and produced the same scores. The active parent's
subject inventory and scores matched the external baseline. Original repository files stayed
byte-identical. The previous evidence export and kit were reproduced byte for byte after
rollback. The transfer test also rejects a second simultaneous publisher, altered content
under the original digest and repinned changes to evidence, scores, checks or nested sources.
This proves a publication handoff under shared inputs. The operator still supplies a comparison
copy. Do not infer ongoing autonomous collection, upstream consent or a new trust relationship.

A minimal-environment replay initially failed. Implicit portal inspection and assessment
collection had used extra connectors on the developer's PATH. The builder now omits those
collectors explicitly. Both transfers and rollbacks passed with an empty home, no credential
environment and only the released CLI, workspace connector and Python environment on PATH.
The evidence exports matched the original builds. The internal snapshot number changed,
so a pin from the earlier build must be reviewed again. The test now checks that the parent
inventory includes only the projects it measures.
