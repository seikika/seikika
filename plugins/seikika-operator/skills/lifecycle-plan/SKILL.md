---
name: lifecycle-plan
description: Discover which scorecard rules and rubric judgments apply before editing, committing, opening a PR, running CI or auditing a checkout. Use when an agent needs to see outstanding evidence or explain a stage gate.
---

# seikika lifecycle plan

1. Choose the stage named by the workflow. Use the portal and connector options used by that workflow.
2. Read the rule outcomes, judgment states and gate result. For each due judgment, use the assessment brief to review its evidence.
3. Run the plan again after recording the judgment. Use the pre-commit stage to check the staged policy, evidence and saved verdicts together.

```sh
seikika lifecycle plan --portal .seikika --at pre-edit
seikika lifecycle plan --portal .seikika --at ci -o json
```

On error, check the portal path and selected entity or rubric. A blocked gate exits 1 and lists its findings. An evaluation error exits 2.
