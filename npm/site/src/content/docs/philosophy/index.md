---
title: Seikika project charter
description: Why Seikika exists and how teams discover, test, share, challenge, and improve software standards.
---

Seikika exists to help people and agents make good software. That requires good standards, engineered with the same care as the software they govern. The command-line interface (CLI) lets a team examine evidence in one repository. A catalog and a shared developer portal let other teams find that evidence, understand what it means, and decide which standards to adopt.

For an example where teams reached different conclusions about the same requirement, follow the [two-team release policy hearing](/philosophy/agent-trials/#when-two-teams-disagree-and-both-have-evidence). To evaluate a practice in your own project, start with the audit below.

## Start by auditing one repository

Before installing anything, ask what standards the team already follows. Look at the software, the checks people run, recent code reviews, and the evidence behind a release decision. Why does each standard matter? What makes it a good standard for this software? Are we meeting it? What should change, and how?

The people responsible for the software decide what matters. Helping teams make that first audit has shaped Seikika’s recent work on repository evidence and on checks for the standards themselves. A reviewer may catch a risk that no tool measures. A check may pass on every build and still protect an outcome nobody needs. Keep, revise, or drop a requirement on the strength of what you find. [Try the first audit](/start/quickstart/#audit-your-repository)

## Write standards as executable documentation

A standard should let two readers reach the same decision. Before changing a file, a developer or agent should be able to say who the requirement applies to, what outcome it protects, what is required, and what evidence would change the decision. Name the owner who can resolve an ambiguous case. A reader should be able to find those answers without learning the expression language used by the checker.

For example, a package author can require a Python module to stay within a configured line limit. Give the operator a passing file, an over-limit file, the command to run and the finding to expect. Then try a different change: replace addition with subtraction on the same line. The size check still passes. The consumer's arithmetic test catches the defect. Stating both outcomes tells a reader exactly how much confidence to place in each check. [File-size package](/packages/file-size/) · [Executable consumer example](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

Keep the tools that work in the software’s own ecosystem. For example, a Python team can run its linter directly with its usual configuration and reproduce the finding outside Seikika. Scorecards and packages give the requirement, evidence, and repair guidance a common form that teams can share across languages and kinds of software. [Use findings from an existing tool](/packages/sarif/)

Maintain the obligation, scope, rationale and repair guidance alongside the executable rule. Generate the long-form reference and task skills from those sources. When a decision requires judgment, publish the rubric and record the reviewer, evidence and revision. An agent can use the skill to start its work and a human can inspect the same requirement or challenge its reasoning. [Generated skills](/operators/compiled-skills/) · [Assessments](/operators/assessments/)

Apply the same discipline to the standards themselves. A passing fixture shows what a check did on that input. A consumer trial shows whether following the advice helped someone finish the task. A claim of independent adoption or cross-harness portability needs its own evidence. [Review a standard](/packages/meta-scoring/#review-the-advice-a-standard-gives) · [Good Standard, Bad Standard methodology](https://goodstandardbadstandard.com/about/)

### The default workflow for internal builds

Before editing, find the applicable scorecard, track, campaign targets and review criteria. Start with the generated task skill where one exists, or read the portal and its standard directly. After editing, run the scoped deterministic checks, exercise the consumer behavior the standard protects, and collect evidence for any required judgment. Include the results and remaining uncertainties in the normal pull request handoff. When an instruction fails on a real consumer, send the owner the counterexample so the workflow can evolve. [Working with generated skills](/operators/compiled-skills/) · [Recording assessments](/operators/assessments/)

## Decide what a check can establish

GitHub Agentic Workflows recommends deterministic jobs for builds and tests and agents for work that needs interpretation. Logan Volkers credits that distinction with a further insight for Seikika. As tools improve, the boundary between judgment and a repeatable test moves. [About GitHub Agentic Workflows](https://github.github.com/gh-aw/about/)

Reviewers once had to catch mistakes that type checkers, linters, borrow checkers, coverage tools, and static analyzers can now identify reliably. Each answers a specific question. Coverage, for instance, can tell you which lines ran. A reviewer still has to decide whether the tests cover the failure a user cares about.

Consider a guide that tells a reader to find the score in the `level` field of a `seikika skills check` response. Start with a rubric for whether a reader can complete the task. A person or an agent can follow the guide, cite the response they saw, and explain where the instructions helped or failed. Once the field has a stable contract, test its presence directly. Keep a reader trial for whether the explanation helps someone interpret the value. For instructions aimed at a coding agent, watch whether the agent can apply them to a real change. As better checks emerge, share them so other teams can use them and keep judgment where the evidence still requires it. [Documentation review guide](/maintainers/writing/)

## Raise the floor from the real baseline

A team can have a reliable coverage tool and still need to choose a sensible target. If coverage is 30% today, a 90% gate tomorrow would block changes that improve the software. Record the baseline, catch new regressions, and choose an achievable next step, such as exercising the untested recovery path. Once the tests are in place, record the improvement as the new floor. This is a **ratchet**. Deciding how fast to raise that floor is separate from deciding what the tool can measure. [Gate pull requests against a baseline](/operators/ci/)

## Share a standard after proving it locally

In one repository, try the check on a real defect it should catch and on a change it should allow. Ask someone seeing the failure to use the advice to fix it. Refine it, give it an owner, then version the rule, fixtures, and guidance together so another team can pin the package and try it.

Before promoting it to a shared requirement, compare results across teams and let the people accountable for the gate decide where the evidence warrants enforcement. Local packages and CI gates are available today. Automatic promotion from a repository to a fleet-wide requirement remains a design. [Package a standard](/authors/) · [Federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)

As software and tools change, a counterexample may justify narrowing a rule, replacing it, or retiring it altogether. For a replacement, publish a successor, explain which cases changed, and let teams compare the two versions before moving their gate. Retire the old requirement once its consumers have a migration path.

## Give affected teams a voice

The people who carry out a standard often see its defects first. A package author can test a rule on ten repositories and still miss what it does to the eleventh. Teams need a way to bring that experience back to the author, including when their agent finds the problem.

A team can agree that every release needs approval and still reject a requirement to put approval in a particular workflow file. If a generator overwrites that file, the team can show the author what happens on the next build. The disagreement is about where the approval lives. A failing check alone tells the author very little about it.

Seikika calls an explicit, reasoned rejection of a requirement **rebellion**. This principle applies to standards written by the team itself, imported in a package, drawn from an external source or assigned by another portal. The team states its position. The person responsible for the gate decides what can run. The source steward decides whether to change the standard. [Research on speaking up and handling dissent](/philosophy/dissent/)

For agents, make that permission explicit in the adoption instructions: “Test the requirement against the consumer’s contract. If it breaks the contract, show the counterexample and use the action your charter grants.” The team’s own authorization policy gives its agent standing. A reproducible example gives the author something to decide. [Agent workflow](/agents/reads/#when-an-assigned-standard-conflicts-with-the-work) · [What happened under an ordinary adoption request](/philosophy/agent-trials/#does-the-task-prompt-have-to-invite-dissent)

## Make a score explainable

People should be able to see which observation led to a score and who made a judgment about it. A waiver records a decision to accept a particular failure. The evidence stays available so the next person can understand the decision. The same principle matters when a team challenges a rule that currently passes. [How scorecards work](/concepts/scorecards/) · [How operators review exceptions](/operators/standards/)

## Test the cost of following our advice

A standard may be correct yet expensive to understand or implement. Seikika's developer experience benchmarks compare agents doing real tasks, set the success criteria in advance and publish losses. Use those results when deciding whether to add a step for every team. [Benchmark method and results](/concepts/dx-benchmarks/)

## How each role contributes

- [Maintainers](/maintainers/) test whether Seikika preserves the evidence and whether its own standards help contributors make a good change.
- [Operators](/operators/) audit the team’s practices, choose which standards apply, and set gates the team can justify.
- [Package authors](/authors/) prove a standard locally and give other teams a tested version they can pin, reproduce, and question.
- [Users and their agents](/users/) trace a finding back to the software, fix a real defect, and bring the owner a counterexample when the rule misleads.

## How the project got here

Logan recalls starting with a quick proof of concept in the Backstage and Port space. The initial README contained only “toolbox.” The first research and plan then examined the developer portal landscape. Later, the project explicitly prioritized proving value in a single repository. The next decision restored parallel work on the shared portal so each use case could earn its own evidence. This charter explains the purpose those efforts serve today. [Initial README](https://github.com/seikika/seikika/blob/835923dea3b02cc9f4e6dc1a96875cd94230aefe/README.md) · [Early research](https://github.com/seikika/seikika/blob/aeb6d82380f962bca2a6283b620fe55b563252a7/docs/research.md) · [Repository focus](https://github.com/seikika/seikika/commit/c47db54e8b35218026d2ad099d57b3b24eb48bf0) · [Decision to prove both ends](https://github.com/seikika/seikika/commit/8edce9825e1b776b42a69dbc13bae856b2cfff41)

Three existing design constraints guide that work. Keep deployment simple with one image and Postgres. Give agents a testable development lifecycle in each role. Keep the components behind replaceable contracts so adopters can change tools as better ones emerge. [Architecture goals G1–G3](https://github.com/seikika/seikika/blob/main/docs/plan.md#charter-goals-added-2026-11-20-d33d35)
