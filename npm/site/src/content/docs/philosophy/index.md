---
title: Seikika project charter
description: Why Seikika exists and how teams can make standards auditable, easy to follow, and easy to share.
---

“Switch from npm to pnpm.” Everyone agrees. Then someone opens a pull request that uses Bun. Would you merge it?

Before you can answer, you need to know which repositories have to switch, by when and whether the team agreed to allow other package managers. We build Seikika to help people and agents answer questions like these in the course of making software.

Some of your team's most valuable engineering knowledge is buried in pull request comments. A reviewer spots a problem, explains it and helps the author fix it. How can we help the next person avoid making the same mistake in the first place?

Our first goal is to **turn professional judgment into executable knowledge**. Keep an example that exposes the mistake. Give the next contributor a way to reproduce it, try a repair and recognize the cases that still need a reviewer.

We want teams to be able to audit a standard, follow it in their everyday work and share it when it proves useful. You can start with the command-line interface (CLI) in one repository. A shared portal gives other teams a place to inspect the evidence and decide whether to adopt the same standard. [See two teams challenge a release policy](/philosophy/agent-trials/#when-two-teams-disagree-and-both-have-evidence)

## Start by auditing one repository

Read a recent code review and look at the checks that ran. Which problems did the tools catch? Which ones did a reviewer have to spot? Pick one requirement and ask what would go wrong if the team stopped following it.

The people responsible for the software decide what matters. If nobody can remember why a check blocks a release, find a change it caught. Would you still want to stop that change today? The answer may give you a reason to keep the check, revise it or retire it. [Try the first audit](/start/quickstart/#audit-your-repository)

## Write standards as executable documentation

A standard should give two readers the same basis for a decision. Before changing a file, a developer or agent should be able to say who the requirement applies to, when it applies, what outcome it protects, and what evidence would change the decision. State whether it is required, recommended, or optional. Name who owns exceptions and ambiguous cases.

A reader should be able to find those answers without learning the expression language used by the checker. The internet's RFCs use explicit keywords for the strength of an obligation. Standards also need evidence and a way to try the behavior. [RFC 2119 and 8174, Best Current Practice 14](https://www.rfc-editor.org/info/bcp14)

Prefer a repeatable check when the available evidence can decide the question. A lockfile, a pinned package manager, and the install command in CI can provide evidence about the pnpm rollout. Define which evidence would count as a regression and what an approved exception covers.

For something that needs judgment, publish a rubric with observable criteria and examples. Asking whether everyone believes in the migration can tell you what people report. The install and its artifacts tell you what happened.

For example, a package author can require a Python module to stay within a configured line limit. Give the operator a passing file, an over-limit file, the command to run and the finding to expect. Then try a different change: replace addition with subtraction on the same line.

The size check still passes. The consumer's arithmetic test catches the defect. Stating both outcomes tells a reader exactly how much confidence to place in each check. [File-size package](/packages/file-size/) · [Executable consumer example](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

Keep the tools that work in the software’s own ecosystem. For example, a Python team can run its linter directly with its usual configuration and reproduce the finding outside Seikika. Scorecards and packages give the requirement, evidence, and repair guidance a common form that teams can share across languages and kinds of software. [Use findings from an existing tool](/packages/sarif/)

Give every standard prose that explains what it asks and why. Maintain the explanation, examples and repair guidance alongside the executable rule. Use runnable fixtures or a simulator to show what changes when an input changes. When a decision requires judgment, record the rubric, reviewer, evidence and revision. People and agents can use the same sources to act on a requirement or challenge its reasoning. [Generated skills](/operators/compiled-skills/) · [Assessments](/operators/assessments/) · [Federation evolution simulator](/federation/evolution/)

Apply the same discipline to the standards themselves. A passing fixture shows what a check did on that input. A consumer trial shows whether following the advice helped someone finish the task. A claim of independent adoption or cross-harness portability needs its own evidence. [Review a standard](/packages/meta-scoring/#review-the-advice-a-standard-gives)

### The default workflow for internal builds

Before editing, find the applicable scorecard, track, campaign targets and review criteria. Start with the generated task skill where one exists, or read the portal and its standard directly. After editing, run the scoped deterministic checks, exercise the consumer behavior the standard protects, and collect evidence for any required judgment. Include the results and remaining uncertainties in the normal pull request handoff.

When an instruction fails on a real consumer, send the owner the counterexample so the workflow can evolve. [Working with generated skills](/operators/compiled-skills/) · [Recording assessments](/operators/assessments/)

## Decide what a check can establish

GitHub Agentic Workflows recommends deterministic jobs for builds and tests and agents for work that needs interpretation. Logan Volkers credits that distinction with a further insight for Seikika. As tools improve, the boundary between judgment and a repeatable test moves. [About GitHub Agentic Workflows](https://github.github.com/gh-aw/about/)

There was a time when reviewers checked JavaScript syntax by hand. Today, a developer installing Rust with the default rustup profile gets Cargo, a test runner, a formatter and a linter alongside the compiler. A whole set of decisions about how to build and check a project comes with the language.

What do we still ask of a reviewer today that tomorrow’s tools could handle? Think about the last mistake a reviewer caught. How could we help the next person avoid making it in the first place?

Suppose you’re writing a guide to `seikika skills check`. You know where to look for the score. Can a new contributor find it? Give them the guide and ask them to show you the `level` field in the response. A reviewer can cite what happened and explain which instruction helped or got in the way.

Once the field has a stable contract, test its presence directly. Keep a reader trial for whether the explanation helps someone interpret the value.

For instructions aimed at a coding agent, watch whether the agent can apply them to a real change. As better checks emerge, share them so other teams can use them and keep judgment where the evidence still requires it. [Documentation review guide](/maintainers/writing/)

### Decide when to retire a manual check

A customer pays for an order. The payment goes through, but the connection drops before the confirmation arrives. The checkout service tries again. What keeps the customer from paying twice?

Save examples of a successful retry and a duplicate charge. Write a test that drops the response after payment and counts the charges after the retry. You should see exactly one.

Before you retire the manual check, compare what the test catches with what reviewers catch. If a duplicate charge through a second provider slips through the test, you’ve found the next case to add. [Deterministic operations in GitHub Agentic Workflows](https://github.github.com/gh-aw/patterns/deterministic-ops/)

Standards need standards too. A scorecard could reward every service that has a retry test, even when the test never counts charges. Challenge the scorecard with that shortcut. Our goal is for authors to share the evidence behind their advice with each version, so adopters can tell which claims they can reuse and which they need to verify in their own software. [Review a scorecard](/packages/meta-scoring/)

## Raise the floor from the real baseline

A team can have a reliable coverage tool and still need to choose a sensible target. If coverage is 30% today, a 90% gate tomorrow would block changes that improve the software. Record the baseline, catch new regressions, and choose an achievable next step, such as exercising the untested recovery path.

Once the tests are in place, record the improvement as the new floor. This is a **ratchet**. Deciding how fast to raise that floor is separate from deciding what the tool can measure. [Gate pull requests against a baseline](/operators/ci/)

## Make the approved way easy to follow

A check can reveal drift. A starter, framework, or local command can prevent it by producing the right setup in the first place. For a pnpm migration, the team can pin pnpm, provide a command to install dependencies, and use that same command in CI. A clear gate can then catch an in-scope regression and show how to fix it. The team still owns the rollout date, exceptions, and decisions about where to enforce the rule.

Storybook's installer is an example of a tool that helps a team get to a working setup. Where a tool leaves that work to each team, a Seikika package can be a place to bring the setup guide, agent skill or plugin, CI check, and local commands for Mise or npm scripts together. Start with tools that teams can still run directly. [Storybook installation](https://storybook.js.org/docs/get-started/install) · [Author a standards package](/authors/)

## Author a standard once and publish it where people work

Writing a standard, getting it adopted, and keeping it current are hard. We ran into that problem while building Seikika. We needed standards for our own code and found that they were hard to find and enforce. We use Seikika on this repository to learn where coverage reports, scorecards, assessments, and generated skills help and where the workflow still asks too much of authors and adopters. [Seikika’s own report](/report/)

Human publishing separates the source an author edits from the format a reader opens. A team can maintain content in a database, Markdown files, or a content management system, then build a website, a PDF, or an EPUB from it. The team can revise a passage once and republish every edition. [Pandoc output formats](https://pandoc.org/MANUAL.html#general-options)

Standards need the same approach. The source holds more than prose. It links a versioned requirement to its scope, owner, rationale, check, rubric, and examples.

A portal or report can show the requirement and its evidence.

A documentation build such as Astro can publish a human reference as HTML. A coding agent can use an Agent Skill in its editing workflow, and Open Code Review can load a checklist beside the diff. `AGENTS.md` is another format where repository guidance could be published in the future. [Publishing standards for people and agents](/operators/compiled-skills/)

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

Logan recalls starting with a quick proof of concept in the Backstage and Port space. The initial README contained only “toolbox.” The first research and plan then examined the developer portal landscape. Later, the project explicitly prioritized proving value in a single repository.

The next decision restored parallel work on the shared portal so each use case could earn its own evidence. This charter explains the purpose those efforts serve today. [Initial README](https://github.com/seikika/seikika/blob/835923dea3b02cc9f4e6dc1a96875cd94230aefe/README.md) · [Early research](https://github.com/seikika/seikika/blob/aeb6d82380f962bca2a6283b620fe55b563252a7/docs/research.md) · [Repository focus](https://github.com/seikika/seikika/commit/c47db54e8b35218026d2ad099d57b3b24eb48bf0) · [Decision to prove both ends](https://github.com/seikika/seikika/commit/8edce9825e1b776b42a69dbc13bae856b2cfff41)

Three existing design constraints guide that work. Keep deployment simple with one image and Postgres. Give agents a testable development lifecycle in each role. Keep the components behind replaceable contracts so adopters can change tools as better ones emerge. [Architecture goals G1–G3](https://github.com/seikika/seikika/blob/main/docs/plan.md#charter-goals-added-2026-11-20-d33d35)
