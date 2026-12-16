---
name: assess-check
description: >-
  Validates a portal's assessment files and lists, per rubric, which entities are fresh, stale or missing. Use when checking assessments for drift, and before trusting a committed judgement.
---

# seikika assess check

1. Run the command on the portal. A plain listing runs only the connectors that create the judged
   entities and supply their versions, and names the ones it leaves out, so a slow runner costs
   nothing unless a rubric reads it. A `--queue` or `--campaign` run reads scorecard results and
   needs the full input set: there, skip the slow ones the portal's CI skips.
2. Read fresh, stale and missing. Fresh means the subject version and any recorded rubric hash match. Stale means at least one version changed. Missing means no file.
3. Brief stale entities for the review you are performing. Routine CI reports staleness. Use
   `--require-fresh` for the release preflight or an explicitly high-risk change.

For measurements shared with a report, use the same trusted `--evidence-plan PATH`
and `SEIKIKA_EVIDENCE_SHA256` for the queue. Check `evidence.planSha256` and the
connector statuses in the run manifest. Keep these settings scoped to the check.
[Evidence plan guide](https://seikika.com/operators/evidence/).

```
seikika assess check .seikika
```

Do not delete an assessment to turn stale into missing. Invalid files always fail, including assessments missing a verdict for a rubric criterion.

For a campaign, use `--queue --campaign NAME --rubric RUBRIC --with-briefs` to collect a bounded
worklist and its briefs in one pass. Choose a next action with `--action`. Hand off independent
reviews when the queue names the original assessor, and use the reported assessment path for updates.
Check `recordedAssessor` and `recordedContributors` for the authors of an existing verdict.
Use `assessedEntity` on a review row when requesting the original subject's brief.
For review repairs and evidence requests, add `--with-primary-briefs` to get the current original
brief in the same run. With shared rubrics, read its criteria from the entry named by `primaryRubric`.
For a handoff, rerun the same scope with `--reviewer NAME` once an independent reviewer is assigned.
An earlier self-review remains visible while the new assignment gets a fresh brief.
Add `--share-rubrics -o json` for a batch with many briefs. Read each brief's criteria and guidance
from the top-level `rubrics` entry named by its queue item's `rubric` field.
Read `campaignProgress` for verification totals in the selected scope and across the campaign.
For an explicit cohort, compare `selected.meetingEntities` across runs to identify changed passes.
Add `--require-meets` to the campaign queue command to verify completion. It exits with code 1
if the scope is empty, any subject lacks an applicable rubric, or any subject is below Meets.
Action filters and display limits leave the gate unchanged.
Read the result and failure counts from `campaignProgress.meetsGate` in JSON and run manifests.
Run the check again with `--entity ID --rubric RUBRIC --require-fresh` after updating that subject.
Use `--run-manifest PATH` to retain campaign progress, version, connector and output evidence for the
verification run.
