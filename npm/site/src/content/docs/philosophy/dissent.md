---
title: Why teams need room to dissent
description: What research on psychological safety, employee voice and technical dissent contributes to the design of Seikika standards.
---

A team tells you that a rule you wrote would break their build. How you answer will influence whether they bring you the next problem.

Thank them, describe the failure in terms they recognize and tell them who can change the rule. You can do all three even if you eventually decide to keep it.

## What makes speaking up possible?

Amy Edmondson studied 51 teams in a manufacturing company. Team members' shared sense that they could take interpersonal risks was associated with learning behaviors such as seeking feedback and discussing errors. James Detert and Ethan Burris studied 3,149 employees and 223 managers in a restaurant chain. Employees' perceptions of managerial openness were associated with speaking up to improve the organization, and perceived psychological safety helped explain the relationship.

These findings concern people in specific workplaces. Applying them to the operators who instruct agents is a design choice. Whether an agent recognizes a defective standard is a separate empirical question. [Edmondson, 1999](https://doi.org/10.2307/2666999) · [Detert and Burris, 2007](https://doi.org/10.5465/amj.2007.26279183)

Kim Scott's *Radical Candor* offers a practice a steward can use today. Ask for criticism, listen to it and show the person what you did with it. A useful response might be, “I tried the example you sent.

The generated file lost its approval step on the next build. Can we verify the deployment still requires approval?” That response acknowledges the team's work and gives both parties a test. Give people a confidential route when public disclosure could expose a customer or put the person who spoke up at risk. [Scott on responding to criticism](https://www.radicalcandor.com/blog/reward-the-candor)

## Who gets a say?

Albert Hirschman's distinction between *exit* and *voice* helps explain why an author learns so little when a consumer silently drops a package. Voice gives the consumer a way to stay involved and seek a change.

Elinor Ostrom's studies of arrangements for governing shared resources describe affected people participating in rule changes and resolving conflicts close to where they arise. For Seikika, the inference is to give an affected team standing to object and a clear route to the authority responsible for shared obligations. [Hirschman, *Exit, Voice, and Loyalty*](https://books.google.com/books?id=Owe3AAAAIAAJ) · [Ostrom, *Beyond Markets and States*](https://doi.org/10.1257/aer.100.3.641)

A reviewer can test one counterexample even when every other team accepts the standard. The IETF's account of rough consensus asks a working group to address substantive objections. NASA's formal dissent procedure asks parties to identify agreed facts, record their different positions and recommendations, and provides for appeal.

Both precedents inform the playbook's reasoned response and independent appeal. The organization remains accountable for who can grant relief from a binding obligation. [IETF RFC 7282, section 3](https://www.rfc-editor.org/rfc/rfc7282#section-3) · [NASA Governance and Strategic Management Handbook](https://nodis3.gsfc.nasa.gov/NPD_attachments/N_PD_1000_000C_December2023.pdf)

## How to hear an objection

| What you hear | What to do |
|---|---|
| “We agree with the rule and can implement it after release.” | Record the rollout delay. Ask what would help the team finish. |
| “We accept this failure for one entity.” | Review the scope and reason for a waiver. Keep the finding visible. |
| “We reject the requirement for this revision because regeneration undoes the change.” | Record the team's declaration, test the counterexample, and identify who owns the gate while the case is open. |
| An agent asks about a defect without authority to speak for the team. | Hear the concern and ask an authorized adopter to decide the team's position. |
| Nobody has responded. | Check who actually received the standard. Intent remains unknown. |

A rejection count measures declarations among teams you observed. Read it with reporting coverage, unanswered cases and verified fixes. Reward a steward for handling a hard objection fairly. Ranking agents or teams by how often they reject rules gives them an incentive to hide objections or manufacture them.

The playbook sets out the decision rights, review process, protocol and measures. It also gives examples for deciding whether a disputed gate should continue to enforce. The research on this page explains those choices. Agent trials test their implementation and usability. [Standard rebellion playbook](https://github.com/seikika/seikika/blob/main/docs/design/standard-rebellion.md) · [How Seikika benchmarks agent work](/concepts/dx-benchmarks/)

## How agents used this in practice

On 28 November 2026, independent agents used Seikika on two Rust projects to decide whether to adopt a release requirement or record an objection. The trial report covers clear and disputed cases, what reviewers could verify, and where the scoring method itself needs work. [Agent trial evidence](/philosophy/agent-trials/)

Agents can also challenge the requirement to adopt Seikika or the conventions that govern how a team writes standards. A versioned hearing goes to the issuer responsible for that decision. [Challenge the standard for standards](/philosophy/meta-standard-rebellion/)
