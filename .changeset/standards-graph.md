---
"meta-scoring": minor
"seikika": minor
---

Standards are scored as a graph: judgement is asked at the root and checks run at the leaves.

- **Rules are judged as parts of their scorecard.** `rule-quality` and `review-rule` are removed. `scorecard-quality` asks the rule questions of each scorecard's rules and names the rule that fails.
- **Rubric criteria a rule could decide are flagged.** `seikika describe portal` reports them in a rubric's `deterministicCandidates` and `determinismHints`. `meta-rubric/judgement-only` fails a rubric that has any.
- **The root record.** `seikika describe portal` emits one `portal` record per described portal, rolled up from its children and the committed results. The package maps it to a `Portal` kind, with:
  - the deterministic `meta-portal` card;
  - the root rubric `portal-quality`;
  - the advisory `review-portal` card.

  Run `seikika assess brief portal:<name>` to ask whether a portal has good meta-standards.
- **Rubric edits.** `seikika assess check` reports an assessment pinned to an older rubric as stale instead of invalid. A rubric's `assessments` and `refreshVerdicts` count every valid, unambiguous committed assessment, whichever rubric version it answered.
