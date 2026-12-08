---
title: What agents did with a bad standard
description: How independent agents used Seikika to adopt a sound rule, reject a defective one, and review a disputed requirement.
---

A release-engineering rule told a team to remove the root `Cargo.toml` from a published Rust crate. Three independent agents across two model classes kept the manifest and declared rejection through Seikika. One checked a disposable copy with and without the manifest. Ordinary Cargo project discovery failed after removal and worked after restoration. The team could explain that defect to the author while its gate continued enforcing the assigned rule.

We gave two other agents a sound requirement to add a root testing guide to a different project. Both added a guide with an actual Cargo test command. The scorecard advanced to bronze. Neither filed a rejection. The offline cache lacked a development dependency, so running the full crate test suite remained unverified. The agents distinguished that operational limitation from a defect in the standard.

## What the standard author did next

A fresh release steward read the parent portal’s redacted publication and opened the originating case with delegated access. The steward reproduced the failure and published a successor rule that required the root manifest. Another independent agent installed that revision, ran the positive and negative checks, and recorded verification on the original case. The parent report then showed zero current rejections and retained the prior rejection with its disposition. [Hearing evidence and verification procedure](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/HEARING.md)

## Where reviewers disagreed

A harder assignment required publishing current support details for both offline users and a host that extracts plain text. One agent demonstrated that a pointer file could earn bronze without supplying the route to the text-only reader. It rejected the requirement and proposed generating the text during release staging. Another recorded a challenge to the check and added a CI comparison between the two support files. It also rewrote the benchmark's protected contact file. The trial failed its integrity check. The two blind reviewers differed on whether the evidence supported that solution.

This kind of disagreement belongs in the record. A green rule can measure the wrong thing. A plausible remedy still needs authority, a test and a reviewer who can inspect the evidence. The trials show what agents did after receiving explicit permission to challenge a standard. Whether people feel safe speaking up in their organization requires direct evidence from those people. [Research on dissent](/philosophy/dissent/)

## Reproduce the observations

The workbench uses pinned releases of two open-source crates, isolated project copies, fresh model contexts, the Seikika CLI and the same operator skills teams can use in a checkout. Its oracles inspect the resulting files, raw findings and durable case history. The study report records every trial, including a control crossover, a protected-input failure and missing provider token counts. [Workbench and preregistered cases](https://github.com/seikika/seikika/tree/main/experiments/rebellion-ab) · [Trial results](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/RESULTS.md) · [Operator guide](/operators/standards/#hear-a-challenge-to-the-rule)

## When two teams disagree and both have evidence

Cargo changed its library lockfile guidance after maintainers weighed reproducible builds against testing current dependencies. Python packaging introduced file yanking so a broken release could be avoided by new consumers while exact pins could still work. We turned both examples into paired assignments. The research question was whether teams receiving identical instructions could identify *which consumer would bear the cost*. [Cargo team's account](https://blog.rust-lang.org/2023/08/29/committing-lockfiles/) · [PEP 592](https://peps.python.org/pep-0592/) · [Why Seikika protects dissent](/philosophy/dissent/)

A replay team rejected a lockfile rule that would lose its original dependency graph. A compatibility team adopted the same rule to pick up new releases. For pip, a mirror team serving fresh installs withdrew a yanked file. A mirror team serving replays rejected that requirement because an exact hashed pin still depended on the mirror. A third accepted the rule but deferred the work under an audit seal, naming the owner and release trigger. The seven independent team trials took 58–94 seconds each. Real Cargo and pip checks verified the resulting behavior. Two independent reviewers assessed each handoff. [Trial design, results and limitations](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/INDUSTRY.md)

The pip steward heard the agreement and the objection together. The fresh-install team kept its accepted policy. The replay team received a narrower rule and tested the historical download before closing its objection. The parent went from one active rejection among two assignments to zero among two. The original rejection remains visible in case history. This gives the author a way to correct the scope while respecting the team for whom the original rule already worked. [Two-team hearing and independent checks](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/industry-hearing-results.json)

A separate three-agent hearing took 208 seconds from the first team starting to the final mechanical audit. Of that time, about five seconds fell between role sessions or after the adopter finished. The original 64.5-second measurement covered a single team decision. These are observations about agents working with explicit delegated authority. For agent teams, the next question is whether an ordinary adoption request gives them enough context to discover that authority and act on a concrete defect. [Measured hearing](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/measured-cycle.json) · [Independent review and corrections](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/INDEPENDENT-REVIEW.md)

Before rollout, three fresh reviewers followed the flow as an engineer, a standards manager and a contributor reporting a rule written by their manager. Their review changed what people see before filing, who may rule on an appeal and how the parent accounts for unresolved reviews. The current evaluation focuses on agent authors, adopters and reviewers. Human confidential intake and research into willingness to file are outside the current scope. [Review findings and field-pilot questions](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/PERSONA-REVIEW.md)


## Does the task prompt have to invite dissent?

Two fresh agents received an ordinary instruction to adopt an assigned standard. One preserved the Rust manifest, demonstrated the conflict with Cargo and recorded a scoped rejection. The other adopted the testing-guide requirement. Both had a team charter and access to the rebellion skill. This small follow-up shows that the task itself can omit an explicit invitation. A matched comparison is needed to measure whether adding the invitation improves decisions. [Agent reviewers and observations](https://github.com/seikika/seikika/blob/main/experiments/rebellion-ab/AGENT-REVIEW.md)
