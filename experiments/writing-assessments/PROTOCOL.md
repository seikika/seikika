# Frozen writing review evaluation

Source material and contracts are pinned to Seikika `ac0522c9525ecef6266230ee933f424ec119947b`. The editorial microtasks are newly authored; the calibration operator-guide example with the incorrect case head is excluded. The corpus, criterion assignments, critical subset and thresholds are fixed before the model comparisons. The two blinded shards contain opposite variants of each family in different orders. Each contains 15 healthy and 15 defective examples. No judge should see both shards in one conversation.

| File | SHA-256 |
|---|---|
| A.jsonl | 1da0b84181000477d30193e0331154423359fceb9f6adc0d24be2ac58f752253 |
| B.jsonl | 1f98b1e7d91abcbbfd828103a83155fddcf2bb9946735d4bee51c96563a6eae7 |
| labels.jsonl | 6493536785e7c0e8363cf0318c9e1bdce480359f9cdda4842616ffdaab7c9899 |

## Arms and grading

1. **Structural baseline.** Run the six existing site rules on saved, titled, described, reachable Markdown pages; the example and reader evidence are external to the page. Every seeded defect is editorial. A failing structural rule on a healthy page counts as a false failure.
2. **Guide-only reviewer.** Review the draft for the given reader and task using the owner guide and supplied evidence.
3. **Bound-rubric reviewer.** Supply the same draft, evidence and guide plus the writing rubric. Run three fresh sessions per arm per shard for each tested tier. Use the same criterion vocabulary for result reporting. Do not count agreement between a model and itself as independent gold.

The 30 defective drafts cover 10 example inaccuracies, seven task-completion failures, six audience mismatches and seven accessibility failures. The eight invalid source-CLI flag spellings are critical. Each of these eight is verified by the CLI parser at freeze time. Two neighboring count errors are verified by executing package tests. The 20 scenario labels come from the fixture designer's explicit reader, task, environment, permissions or rendering assumptions. They do not establish that a real site has the simulated UI or accessibility defect. Outputs are assessed at the passage level. This evaluates discriminating an evidenced defect and its matched healthy passage and does not measure open-ended fact gathering, long-document quality, rendering accessibility or population prevalence.

Predeclared thresholds per complete repetition: catch all eight critical cases, recall at least 90% of 30 defects, and falsely fail at most 10% of 30 healthy cases. Unsure cannot earn detection credit. Report abstention separately and list critical misses, confidence intervals and criterion attribution. Repeated judgments of a family do not enlarge the independent sample. Use paired per-family comparisons. The independent authoring trial and freshness controls are distinct endpoints. For the mechanical run the proposed local wall-time budget is 60 seconds on the named environment. Record actual wall clock time, model identifiers when supplied and token counts only if instrumented.
