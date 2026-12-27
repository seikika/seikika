---
id: D01M960H1N0PSBTJ428TSZG1PFF
decided: 2026-12-06T12:00:00Z
---

# Rubrics ask for judgement, not for predictions a run could settle

## Decision Outcome

**A rubric criterion that asks an assessor to predict what running something would show, when that
run can be made, fails `rubric-quality/needs-judgement` (revision 2). Examples are whether a command
works, whether a test passes, whether an agent following the steps reaches the outcome, whether a
router picks a skill, and whether an eval fails without the subject. The replacement is the run:
its result is reported as a fact, and a rule checks the fact. Thought experiments stay where no run
can be made, or where the question is about meaning, intent or adequacy.**

## Decision Drivers

1. **Why: round 2 of checklist triage.** Three model tiers, two batch sizes and two blind
   adjudicators read 23 skill-quality items
   ([experiments/checklist-triage/real/](../../experiments/checklist-triage/real/README.md)).
   - The assessors split most often on `routes-precisely` (10 of 20 subjects), then
     `forbids-the-shortcut` (5) and `steps-reach-outcome` (4). Each of those criteria asks what an
     agent or a router *would* do.
   - The two adjudicators agreed on 17 of 23 items.
   - One model re-reading the same skills agreed with itself on only 0.85 to 0.91 of the verdicts.
   - The frontier adjudicator failed `steps-reach-outcome` on facts that are quick to check by
     running them. Examples: `plan` requires `--base`, and the server answers 401 without a token.
2. **Why: the owner's reading.** Labelling on the swipe page, the owner stopped after six items.
   They concluded that these criteria are like asking a code reviewer "will this compile and work
   as expected": a person or model can guess, but the compiler and the tests prove it. Agents who
   disagree on a criterion are a smell of this kind, and the fix is richer evals that are run, not
   a better-worded question.
3. **This extends the rule this decision builds on.** The rule (meta-standards B8) says a criterion
   that a CEL rule can decide should be that rule. A run that can be made is a fact that does not
   exist yet. Once it is reported, a rule decides the question. Seikika still calls no model (D79):
   the harness or CI makes the run and pushes the result, as it pushes assessments.
4. **What changes now.**
   - `rubric-quality/needs-judgement` moves to revision 2. That stales its verdict in all eight
     rubric-quality assessments, which policy allows until they are re-assessed.
   - `skill-quality` is assessed under it.
   - The design table records the rule as meta-standards B11.
5. **What is not decided.** What replaces `skill-quality`'s run-shaped criteria is open: executed
   skill evals, run with and without the skill, trigger evals for routing, and how their results
   reach the portal. It needs a design that starts from an existing eval runner, as the box-and-tools
   rule requires (D01M7ZRAJT47W11X5X3FEJ6QTX8). Until then the `review-skill` scorecard stays
   advisory.
6. **Known gap.** The deterministic half of B8, the regex candidate grader in
   `crates/seikika-meta-signals/src/determinism.rs`, counts "would" as a sign of judgement, so it
   cannot flag a prediction. A pattern for "would an agent, a router, a command or a test ..." could
   become a candidate signal. It would change which rubrics pass `meta-rubric/judgement-only`, so it
   needs its own change.
