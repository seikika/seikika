---
date: 2026-12-06
---

# Running the commands settles what skill-quality readers split on

- Context: [checklist triage round 2](../../experiments/checklist-triage/real/README.md), closed
  without an accuracy score after the owner labelled six of 23 items on the swipe page. They gave
  one pass and two unsures, and skipped three.
- Both blind adjudicators failed `steps-reach-outcome` on `add-permission` and `add-scorecard`,
  and the owner was unsure. Checked by running, on this branch's build:
  - `seikika plan .seikika` exits 2 with `the following required arguments were not provided:
    --base <BASE>`. Both skills say only "Run `plan`".
  - `seikika plan --local --base examples/reference-portal/seikika.yaml examples/reference-portal`
    prints `No changes.`. The sections it can print are scorecards, fields and access
    (`crates/seikika-derive/src/plan.rs`), with none for the "Declassifications" that
    `add-scorecard` tells the agent to read.
  - `authzLoss`, the gate `add-permission` says a large loss trips, appears nowhere in `crates/` or
    `docs/v1-spec.md` (grep).
- Each check took seconds. Readers could only predict these outcomes, and they disagreed on them.
- Result: `rubric-quality/needs-judgement` revision 2 fails criteria that predict what a run could
  show ([D01M960H1N0PSBTJ428TSZG1PFF](../decisions/D01M960H1N0PSBTJ428TSZG1PFF.md)).
- The two skills' defects themselves are not fixed here.
