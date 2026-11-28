---
title: How Seikika treats standards
description: The principles that guide how people and agents write standards, question them, and learn from their effects.
---

The people who carry out a standard often see its defects first. A package author can test a rule on ten repositories and still miss what it does to the eleventh. Teams need a way to bring that experience back to the author, including when their agent finds the problem.

## Give affected teams a voice

A team can agree that every release needs approval and still reject a requirement to put approval in a particular workflow file. If a generator overwrites that file, the team can show the author what happens on the next build. The disagreement is about where the approval lives. A failing check alone tells the author very little about it.

Seikika calls an explicit, reasoned rejection of a requirement **rebellion**. This principle applies to standards written by the team itself, imported in a package, drawn from an external source or assigned by another portal. The team states its position. The person responsible for the gate decides what can run. The source steward decides whether to change the standard. [Research on speaking up and handling dissent](/philosophy/dissent/)

For agents, make that permission explicit in the adoption instructions: “Test the requirement against the consumer’s contract. If it breaks the contract, show the counterexample and use the action your charter grants.” A charter gives the agent standing. A reproducible example gives the author something to decide. [Agent workflow](/agents/reads/#when-an-assigned-standard-conflicts-with-the-work) · [What happened under an ordinary adoption request](/philosophy/agent-trials/#does-the-task-prompt-have-to-invite-dissent)

## Make a score explainable

People should be able to see which observation led to a score and who made a judgment about it. A waiver records a decision to accept a particular failure. The evidence stays available so the next person can understand the decision. The same principle matters when a team challenges a rule that currently passes. [How scorecards work](/concepts/scorecards/) · [How operators review exceptions](/operators/standards/)

## Test the cost of following our advice

A standard may be correct yet expensive to understand or implement. Seikika's developer experience benchmarks compare agents doing real tasks, set the success criteria in advance and publish losses. Use those results when deciding whether to add a step for every team. [Benchmark method and results](/concepts/dx-benchmarks/)
