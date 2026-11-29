---
title: How Seikika treats standards
description: The principles that guide how people and agents write standards, question them, and learn from their effects.
---

The people who carry out a standard often see its defects first. A package author can test a rule on ten repositories and still miss what it does to the eleventh. Teams need a way to bring that experience back to the author, including when their agent finds the problem.

## Write standards as executable documentation

A standard should let two readers reach the same decision. Before changing a file, a developer or agent should be able to say who the requirement applies to, what outcome it protects, what is required, and what evidence would change the decision. Name the owner who can resolve an ambiguous case. A reader should be able to find those answers without learning the expression language used by the checker.

For example, a package author can require a Python module to stay within a configured line limit. Give the operator a passing file, an over-limit file, the command to run and the finding to expect. Then try a different change: replace addition with subtraction on the same line. The size check still passes. The consumer's arithmetic test catches the defect. Stating both outcomes tells a reader exactly how much confidence to place in each check. [File-size package](/packages/file-size/) · [Executable consumer example](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

Maintain the obligation, scope, rationale and repair guidance alongside the executable rule. Generate the long-form reference and task skills from those sources. When a decision requires judgment, publish the rubric and record the reviewer, evidence and revision. An agent can use the skill to start its work and a human can inspect the same requirement or challenge its reasoning. [Generated skills](/operators/compiled-skills/) · [Assessments](/operators/assessments/)

Apply the same discipline to the standards themselves. A passing fixture shows what a check did on that input. A consumer trial shows whether following the advice helped someone finish the task. A claim of independent adoption or cross-harness portability needs its own evidence. [Review a standard](/packages/meta-scoring/#review-the-advice-a-standard-gives) · [Good Standard, Bad Standard methodology](https://goodstandardbadstandard.com/about/)

### The default workflow for internal builds

Before editing, find the applicable scorecard, track, campaign targets and review criteria. Start with the generated task skill where one exists, or read the portal and its standard directly. After editing, run the scoped deterministic checks, exercise the consumer behavior the standard protects, and collect evidence for any required judgment. Include the results and remaining uncertainties in the normal pull request handoff. When an instruction fails on a real consumer, send the owner the counterexample so the workflow can evolve. [Working with generated skills](/operators/compiled-skills/) · [Recording assessments](/operators/assessments/)

## Give affected teams a voice

A team can agree that every release needs approval and still reject a requirement to put approval in a particular workflow file. If a generator overwrites that file, the team can show the author what happens on the next build. The disagreement is about where the approval lives. A failing check alone tells the author very little about it.

Seikika calls an explicit, reasoned rejection of a requirement **rebellion**. This principle applies to standards written by the team itself, imported in a package, drawn from an external source or assigned by another portal. The team states its position. The person responsible for the gate decides what can run. The source steward decides whether to change the standard. [Research on speaking up and handling dissent](/philosophy/dissent/)

For agents, make that permission explicit in the adoption instructions: “Test the requirement against the consumer’s contract. If it breaks the contract, show the counterexample and use the action your charter grants.” A charter gives the agent standing. A reproducible example gives the author something to decide. [Agent workflow](/agents/reads/#when-an-assigned-standard-conflicts-with-the-work) · [What happened under an ordinary adoption request](/philosophy/agent-trials/#does-the-task-prompt-have-to-invite-dissent)

## Make a score explainable

People should be able to see which observation led to a score and who made a judgment about it. A waiver records a decision to accept a particular failure. The evidence stays available so the next person can understand the decision. The same principle matters when a team challenges a rule that currently passes. [How scorecards work](/concepts/scorecards/) · [How operators review exceptions](/operators/standards/)

## Test the cost of following our advice

A standard may be correct yet expensive to understand or implement. Seikika's developer experience benchmarks compare agents doing real tasks, set the success criteria in advance and publish losses. Use those results when deciding whether to add a step for every team. [Benchmark method and results](/concepts/dx-benchmarks/)
