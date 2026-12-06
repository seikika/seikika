# Measuring the writing standard

Can an operator tell whether a guide lets its intended reader finish the task? The site scorecard checks structural properties such as working links. The writing assessment records a reviewer’s judgment of audience fit, task completion, example accuracy and accessibility. This pilot measured what each catches, whether providing the rubric improves a writer’s revision, and whether Seikika retires a verdict when its evidence changes. [Design and acceptance thresholds](../../docs/design/writing-assessments.md) · [Frozen protocol](PROTOCOL.md)

| Trial | Observation | Decision |
|---|---|---|
| Structural checker on 30 defective and 30 paired healthy excerpts | All 60 earned gold in 7.15 seconds. It missed all eight critical CLI errors. | Keep structural checks for the properties they measure. |
| Guide alone versus guide plus rubric | Each arm caught 30/30 defects and failed 1/30 healthy excerpts in each of three repetitions. Each caught all eight critical errors. | Both met the pilot point thresholds. The rubric showed no incremental detection gain. |
| Criterion assignment | Guide reviewers matched the frozen primary criterion on 30, 30 and 30 failures. Rubric reviewers matched on 30, 26 and 30. | Preserve passage-level reasons. Audience and task judgments can overlap. |
| Authors repairing a consumer guide | All three guide writers and all three skill-plus-feedback writers produced commands that passed all six reader checks. Median elapsed time was about 60 and 61 seconds respectively. | One assignment supplies no evidence of better repair or lower cost. |
| Revision and scope | Ten CLI and catalog comparisons agreed, including after a prose-only edit that still earned structural gold. Missing required evidence blocked a new brief. | Display freshness alongside structural scores. Count only a fresh verdict as current. |

The blind detector sessions made 360 decisions on 60 unique excerpts from one source repository. The distinct-family 95% Wilson intervals were 88.65%–100% for defect recall and 0.59%–16.67% for the healthy false-failure rate. The same healthy excerpt failed because its evidence quoted a neighboring help entry. Two fresh readers classified both versions correctly after we fixed the evidence packet. We retained the original result. Two independent labels per editorial passage agreed on all 40 binary judgments. One model configuration ran the main comparison. The 12 detector sessions took 282.56 seconds including scheduling. Token and billing data were unavailable. [Detection results, diagnostics and reproduction commands](DETECTION.md) · [Author trials, final pages and consumer receipts](authoring/README.md)

## Inspect a real review

The pilot covers two public operator guides. The compiled-skills guide has a fresh pass backed by a real consumer rehearsal and a narrow-viewport keyboard check. The standards guide has a fresh unsure verdict. Its remedy commands were verified, while broader examples and rendered accessibility lacked evidence. In the catalog, open the writing-quality rubric for coverage, then the assessment for reasons and suggested follow-up. Each subject includes the page, canonical guide and its declared evidence inputs. The rubric definition has its own digest. [Scope](../../.seikika/writing-scope.json) · [Evidence](../../.seikika/writing-evidence) · [Recorded judgments](../../.seikika/assessments/writing-quality) · [Operator instructions](../../npm/site/src/content/docs/operators/assessments.md)

From a checkout with the source CLI and workspace connector built, run:

```sh
export SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
target/debug/seikika assess check .seikika/writing --rubric writing-quality -o json
target/debug/seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/operators/standards.md
target/debug/seikika report .seikika/writing -o web --out /tmp/writing-catalog
python3 experiments/writing-assessments/lifecycle.py --out /tmp/writing-lifecycle.json
```

The lifecycle runner creates a disposable checkout and seeds an assessment at the current revision. It compares the saved report with the author’s CLI output, checks invalidation by page, standard and evidence changes and by a criterion's higher revision, and verifies that rewording a criterion, dropping the record's rubric hash or editing an unrelated page preserves freshness. Its receipt records the observed elapsed time. [Lifecycle results](lifecycle-results.json)

**Rollout decision.** Keep editorial judgments advisory. The demonstrated benefit is that an operator can discover which pages were reviewed, read the reasons and tell when the review expires. Before using a criterion to block publication, repeat the paired experiment on unseen, naturally occurring defects across projects, include other model tiers, and measure independent reader success and token cost.

A follow-up tested which standards nine writers could identify **before** editing. All three direct-access writers used the rubric successfully without compiling a writing skill. The experiment also measured discovery of the applicable track and campaign, and what happens when an uninstalled writer can generate a skill on demand. [Pre-edit standards discovery](discovery/REPORT.md)
