---
title: Seikika project charter
description: Why Seikika exists and how teams can make standards auditable, easy to follow, and easy to share.
---

Seikika exists to help people and agents make good software by improving the standards they rely on. Most standards are too vague to use. A team can agree to “switch from npm to pnpm” and still disagree about which repositories move, when the change takes effect, whether Bun is allowed, and what counts as a regression. Good standards make those choices explicit, explain why they matter, and give people a way to tell whether the change worked.

Our first goal is to **turn professional judgment into executable knowledge**. A lesson from one review should help the next team catch the same mistake. We want people and agents to be able to try the check, see why it matters and recognize where it stops working.

Three ideas guide Seikika. Make standards auditable. Make the approved way easy to follow and enforce requirements where the evidence supports a gate. Make standards easier to write, adopt, and share. The command-line interface (CLI) lets a team examine evidence in one repository. A catalog and a shared developer portal help teams find that evidence and decide which standards to adopt. [Two-team release policy hearing](/philosophy/agent-trials/#when-two-teams-disagree-and-both-have-evidence)

## Start by auditing one repository

Before installing anything, ask what standards the team already follows. Look at the software, the checks people run, recent code reviews, and the evidence behind a release decision. Why does each standard matter? What makes it a good standard for this software? Are we meeting it? What should change, and how?

The people responsible for the software decide what matters. Helping teams make that first audit has shaped Seikika’s recent work on repository evidence and on checks for the standards themselves. A reviewer may catch a risk that no tool measures. A check may pass on every build and still protect an outcome nobody needs. Keep, revise, or drop a requirement on the strength of what you find. [Try the first audit](/start/quickstart/#audit-your-repository)

## Write standards as executable documentation

A standard should give two readers the same basis for a decision. Before changing a file, a developer or agent should be able to say who the requirement applies to, when it applies, what outcome it protects, and what evidence would change the decision. State whether it is required, recommended, or optional. Name who owns exceptions and ambiguous cases. A reader should be able to find those answers without learning the expression language used by the checker. The internet's RFCs use explicit keywords for the strength of an obligation. Standards also need evidence and a way to try the behavior. [RFC 2119 and 8174, Best Current Practice 14](https://www.rfc-editor.org/info/bcp14)

Prefer a repeatable check when the available evidence can decide the question. A lockfile, a pinned package manager, and the install command in CI can provide evidence about the pnpm rollout. Define which evidence would count as a regression and what an approved exception covers. For something that needs judgment, publish a rubric with observable criteria and examples. Asking whether everyone believes in the migration can tell you what people report. The install and its artifacts tell you what happened.

For example, a package author can require a Python module to stay within a configured line limit. Give the operator a passing file, an over-limit file, the command to run and the finding to expect. Then try a different change: replace addition with subtraction on the same line. The size check still passes. The consumer's arithmetic test catches the defect. Stating both outcomes tells a reader exactly how much confidence to place in each check. [File-size package](/packages/file-size/) · [Executable consumer example](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

Keep the tools that work in the software’s own ecosystem. For example, a Python team can run its linter directly with its usual configuration and reproduce the finding outside Seikika. Scorecards and packages give the requirement, evidence, and repair guidance a common form that teams can share across languages and kinds of software. [Use findings from an existing tool](/packages/sarif/)

Give every standard prose that explains what it asks and why. Maintain the explanation, examples and repair guidance alongside the executable rule. Use runnable fixtures or a simulator to show what changes when an input changes. When a decision requires judgment, record the rubric, reviewer, evidence and revision. People and agents can use the same sources to act on a requirement or challenge its reasoning. [Generated skills](/operators/compiled-skills/) · [Assessments](/operators/assessments/) · [Federation evolution simulator](/federation/evolution/)

Apply the same discipline to the standards themselves. A passing fixture shows what a check did on that input. A consumer trial shows whether following the advice helped someone finish the task. A claim of independent adoption or cross-harness portability needs its own evidence. [Review a standard](/packages/meta-scoring/#review-the-advice-a-standard-gives) · [Good Standard, Bad Standard methodology](https://goodstandardbadstandard.com/about/)

### The default workflow for internal builds

Before editing, find the applicable scorecard, track, campaign targets and review criteria. Start with the generated task skill where one exists, or read the portal and its standard directly. After editing, run the scoped deterministic checks, exercise the consumer behavior the standard protects, and collect evidence for any required judgment. Include the results and remaining uncertainties in the normal pull request handoff. When an instruction fails on a real consumer, send the owner the counterexample so the workflow can evolve. [Working with generated skills](/operators/compiled-skills/) · [Recording assessments](/operators/assessments/)

## Decide what a check can establish

GitHub Agentic Workflows recommends deterministic jobs for builds and tests and agents for work that needs interpretation. Logan Volkers credits that distinction with a further insight for Seikika. As tools improve, the boundary between judgment and a repeatable test moves. [About GitHub Agentic Workflows](https://github.github.com/gh-aw/about/)

Reviewers once had to catch mistakes that type checkers, linters, borrow checkers, coverage tools, and static analyzers can now identify reliably. Each answers a specific question. Coverage, for instance, can tell you which lines ran. A reviewer still has to decide whether the tests cover the failure a user cares about.

Consider a guide that tells a reader to find the score in the `level` field of a `seikika skills check` response. Start with a rubric for whether a reader can complete the task. A person or an agent can follow the guide, cite the response they saw, and explain where the instructions helped or failed. Once the field has a stable contract, test its presence directly. Keep a reader trial for whether the explanation helps someone interpret the value. For instructions aimed at a coding agent, watch whether the agent can apply them to a real change. As better checks emerge, share them so other teams can use them and keep judgment where the evidence still requires it. [Documentation review guide](/maintainers/writing/)

### Decide when to retire a manual check

Think of a Java compiler. You could ask a reviewer to trace how a class would translate to bytecode. For every build, let the compiler check whether it can compile the class. The team can then spend its review on harder questions, such as whether a retry might charge a customer twice.

When a reviewer spots a duplicate charge, keep a failing example and a successful one. Try a test that simulates a lost response after payment. Check that a retry leaves exactly one charge. Compare the test with review on other cases before retiring that part of the review. If a payment through a second provider escapes the test, keep the new case and revisit the scope. [Deterministic operations in GitHub Agentic Workflows](https://github.github.com/gh-aw/patterns/deterministic-ops/)

Standards need standards too. A scorecard could reward every service that has a retry test, even when the test never counts charges. Challenge the scorecard with that shortcut. Our goal is for authors to share the evidence behind their advice with each version, so adopters can tell which claims they can reuse and which they need to verify in their own software. [Review a scorecard](/packages/meta-scoring/)

## Raise the floor from the real baseline

A team can have a reliable coverage tool and still need to choose a sensible target. If coverage is 30% today, a 90% gate tomorrow would block changes that improve the software. Record the baseline, catch new regressions, and choose an achievable next step, such as exercising the untested recovery path. Once the tests are in place, record the improvement as the new floor. This is a **ratchet**. Deciding how fast to raise that floor is separate from deciding what the tool can measure. [Gate pull requests against a baseline](/operators/ci/)

## Make the approved way easy to follow

A check can reveal drift. A starter, framework, or local command can prevent it by producing the right setup in the first place. For a pnpm migration, the team can pin pnpm, provide a command to install dependencies, and use that same command in CI. A clear gate can then catch an in-scope regression and show how to fix it. The team still owns the rollout date, exceptions, and decisions about where to enforce the rule.

Storybook's installer is an example of a tool that helps a team get to a working setup. Where a tool leaves that work to each team, a Seikika package can be a place to bring the setup guide, agent skill or plugin, CI check, and local commands for Mise or npm scripts together. Start with tools that teams can still run directly. [Storybook installation](https://storybook.js.org/docs/get-started/install) · [Author a standards package](/authors/)

## Author a standard once and publish it where people work

Writing a standard, getting it adopted, and keeping it current are hard. We ran into that problem while building Seikika. We needed standards for our own code and found that they were hard to find and enforce. We use Seikika on this repository to learn where coverage reports, scorecards, assessments, and generated skills help and where the workflow still asks too much of authors and adopters. [Seikika’s own report](/report/)

Human publishing separates the source an author edits from the format a reader opens. A team can maintain content in a database, Markdown files, or a content management system, then build a website, a PDF, or an EPUB from it. The team can revise a passage once and republish every edition. [Pandoc output formats](https://pandoc.org/MANUAL.html#general-options)

Standards need the same approach. The source holds more than prose. It links a versioned requirement to its scope, owner, rationale, check, rubric, and examples. A portal or report can show the requirement and its evidence. A documentation build such as Astro can publish a human reference as HTML. A coding agent can use an Agent Skill in its editing workflow, and Open Code Review can load a checklist beside the diff. `AGENTS.md` is another format where repository guidance could be published in the future. [Publishing standards for people and agents](/operators/compiled-skills/)

That makes Seikika a **content management system for standards**. A change to an executable rule reaches the people responsible for it, the agents applying it, and the checks that evaluate it. The rule can decide whether a receipt module is over the line limit. The rubric and guide still tell a reviewer to verify that the module adds price and tax. Both parts travel with the standard. [Try the line-limit example](/operators/compiled-skills/playground/)

## Share a standard after proving it locally

In one repository, try the check on a real defect it should catch and on a change it should allow. Ask someone seeing the failure to use the advice to fix it. Refine it, give it an owner, then version the rule, fixtures, and guidance together so another team can pin the package and try it.

Before promoting it to a shared requirement, compare results across teams and let the people accountable for the gate decide where the evidence warrants enforcement. Local packages and CI gates are available today. Automatic promotion from a repository to a fleet-wide requirement remains a design. [Package a standard](/authors/) · [Federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)

As software and tools change, a counterexample may justify narrowing a rule, replacing it, or retiring it altogether. For a replacement, publish a successor, explain which cases changed, and let teams compare the two versions before moving their gate. Retire the old requirement once its consumers have a migration path.

## Give affected teams a voice

The people who carry out a standard often see its defects first. A package author can test a rule on ten repositories and still miss what it does to the eleventh. Teams need a way to bring that experience back to the author, including when their agent finds the problem.

A team can agree that every release needs approval and still reject a requirement to put approval in a particular workflow file. If a generator overwrites that file, the team can show the author what happens on the next build. The disagreement is about where the approval lives. A failing check alone tells the author little about that disagreement.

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
