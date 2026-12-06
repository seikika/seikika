---
date: 2026-11-28
pr: 195
commit: cf2a6a6ebd
---

# Transfer of standard-derived skills to package and schema maintenance

From the Seikika checkout root, using the 0.2.1 source CLI and workspace connector on Linux, ran the two `seikika skills check` examples in the public maintainer guide. Both example entities passed. Ran `python3 experiments/standard-skills/evaluate.py --loops 3` with a JSON output path twice. All 45 state, rule and behavioral expectations held in both runs. Twelve independent agent sessions supplied saved artifacts for the paired grader. One agent correctly identified a release concern while leaving the behavioral defect unresolved. The follow-up captured that loss and reran both arms. A separate reviewer checked the retained evidence. The results do not establish a comparative productivity gain. [Setup, results and limitations](../../experiments/standard-skills/README.md)
