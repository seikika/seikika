---
title: Documentation style guide
description: Write clear, accessible Seikika docs with examples readers can run and verify.
sidebar:
  order: 2
---

Write for a capable developer who is new to Seikika. Give them a result they can recognize, explain the terms they need, and show them how to check their work.

For public Rust and npm APIs, use the [SDK documentation comments guide](/maintainers/sdk-docs/).

## Check a page while you write

From the Seikika checkout root, open `.agents/skills/write-seikika-docs/SKILL.md` when you start a draft. It collects the site rules and review steps. Use a source build whose `seikika skills --help` lists `check`. Save the page and run the command below, replacing the example path after `site-page:` with the page you changed.

```sh
seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/agents/reads.md
```

A passing draft has nine rules marked `pass`. On a failure, use the named rule, evidence and suggested fix, then save and check again. If the command cannot find the entity, check the path and working directory. The check reads the working tree, so you can use it before staging a change. Finish the manual review below and record the commands you exercised in your pull request.

After changing the scorecard or the guide sections selected in the recipe, regenerate the committed skill from the checkout root.

```sh
seikika skills compile .seikika/writing-skill.json --out-dir .agents/skills
```

The command prints the installed file path. Review its diff alongside the source change. CI checks that they agree.

## Audience and reading level

- Assume readers of **Start** know Git, files, and a terminal. Introduce continuous integration (CI), the portal manifest, and scorecards before relying on those concepts. Assume no Rust, Kubernetes, or platform engineering experience unless the page needs it.
- Name the primary reader when the task requires a particular role. Operators run portals, package authors publish reusable standards and connectors, users read catalogs and request actions, and maintainers change Seikika.
- Aim for US grade **8–10** in introductory prose and grade **10–12** in operator and reference explanations. Use these ranges to flag difficult passages. Review short sentences and unfamiliar terms by hand. Exclude commands, code, API identifiers, and tables from automated grade estimates. Prerequisites describe technical skills, regardless of the reader's formal education.
- Define new terms in place and use the [glossary](/concepts/glossary/) for a deeper definition. Spell out an abbreviation on first use when its meaning matters. Keep exact names such as `min_snapshot` and `seikika.lock`.

## Voice and tone

| Context | How to write | Example |
|---|---|---|
| Tutorial | Warm, direct, and encouraging. Explain why the step matters. | Record a baseline so the next run can tell you what changed. |
| Procedure | Start with an action verb. Say where the reader works and what they need. | From your repository root, run `seikika doctor .seikika`. |
| Reference | Use present tense and name the behavior, inputs, and limits. | `--ci` exits with an error if the baseline is stale. |
| Troubleshooting | Stay calm. Name the symptom, give a check, and explain how to recover. | If the port is in use, set `--listen` to an unused loopback port. |
| Security and status | State the condition and its consequence. | In development mode, anyone with access to the port can claim any identity. |

Use active voice and address the reader as “you.” Name the program or person that takes each action. Prefer familiar words, one idea per sentence, short paragraphs, and US English. Use sentence case for headings. Avoid idioms, filler such as “simply” and “obviously,” unsupported superlatives, and claims about how long a task takes.

Use **portal** for a configured catalog, **repo portal** for the local reporting workflow, **manifest** for the portal's configuration, and **baseline** for saved results. Introduce **ratchet** as the comparison that catches regressions. Use “software development lifecycle” before “SDLC” where the acronym helps, and name the relevant lifecycle.

## Editorial library

Read the surrounding paragraphs. Choose a situation from the [editorial examples](https://seikika.com/maintainers/writing/#editorial-examples) that fits the reader. For example, “Apply the same release rule to Python and Rust test results” tells readers what “Try OpenClauseSpec” leaves them to guess. Use an existing example to show why a decision matters. Give readers a concrete next step.

## Editorial examples

Borrow the editorial decision and use the facts of your own page. These preferences guide revisions. They add no pass or fail criteria to a review.

### Help a reader get started

> You probably already have engineering standards. Some are written down in your contributing guide, some are enforced by your CI pipeline, and some live in the heads of your more experienced engineers. Read your contributing guide, look through your CI configuration, and ask your more experienced engineers what they look for in a code review.

The editor chose the opening from one draft and the ending from another. “Start by finding out what they are” left the reader to work out where to look. In a tutorial, welcome readers with something they recognize. Save reassurances about what they can skip for the next sentence.

### Give a question a purpose

> After a production incident, your team agrees that every database migration needs a rollback plan. For the first few weeks, reviewers remember to ask for one. Six months from now, how will you know whether the team is still following that agreement? How much work would it take to find out?

The last question gives the reader a reason to consider automation. Follow it with a way to investigate. Skip questions the page has already answered. If a reader needs a command or a field definition, give it to them directly.

In an interactive example, let the reader explain a surprising result. “The Rust suite has eleven passing tests. The tests haven't changed, so why did the decision change?” Give the reader a way to compare the two requirements.

### Name what the reader will do

“Try OpenClauseSpec” leaves the reader guessing whether to install a tool, write a rule or open a demo. “Apply the same release rule to Python and Rust test results” tells them what they can do when they follow the link.

Name the item the reader can trace. In a report about a broken link, “Where did the missing filename come from?” tells the reader what to look for. “Follow one fact” leaves them to work that out. When two repairs are possible, spell out both and say which one the exercise uses.

### Show why a team would use a feature

The editor preferred the [full-stack checkout example](/concepts/federation/) to the cloud infrastructure example. The security team looks for vulnerabilities across all products. The checkout team needs to see every check that affects one release. Those two needs give the reader a reason to consider separate portals.

Look for an existing project example that explains the choice. If a simpler approach would work, say when. Check the details against the example before using them in the story.

### Introduce a term in context

> Save the results of that first scan. This is your **baseline**. Seikika compares subsequent scans against your baseline to catch regressions. We call this comparison a **ratchet**.

Keep the explanation in the story even if you add a callout for later reference. In a first campaign, “If one of ten repositories stops reporting, you still count all ten” explains what happens. In a calculation reference, “denominator” helps readers locate the exact quantity.

### Explain what happened

> You've changed a coding standard and updated the documentation. Your agent instructions and review checklist are now stale.

“Before they go stale” puts the consequence in the future. “Yesterday's instructions” suggests a date the story never established. Check the sequence and use specific details when they explain a cause or change a decision. Name the tool that collected evidence, the rule that evaluated it and the person who decides what to do when those roles matter.

### Help someone investigate a failure

> You're halfway through a rollout and the dashboard goes quiet. Check whether the collector reported zero errors or stopped sending data.

The editor rejected a joke about a reassuring dashboard. Give someone handling an incident a calm way to distinguish plausible causes. Preserve uncertainty until the evidence settles it.

### Review the whole passage

Read the revision with the paragraphs on either side. Could “open a pull request” ask someone to create one when you meant “read the comments on a recently merged pull request”? Check that the example matters to this audience. Skim nearby pages for repeated stories and openings. Keep a good passage intact.

For an unsettled choice, show two versions with the same context and facts. Accept either, neither, or a combination. Save the chosen wording, the alternative and the editor's reason with the closest example. Keep untested interpretations separate. See the [editorial decisions and trial notes](https://github.com/seikika/seikika/blob/main/docs/research-log/2027-01-01-editorial-library.md).

## Write plain sentences

Run `mise run check:writing PATH` from the checkout root on each saved page or component README.
Replace `PATH` with the file path. Vale flags vague link text, internal shorthand and wordy phrases.
Give links a destination a reader can recognize. For example, use “Install the CLI” as the link
text for the installation guide. Fix errors and new warnings before review.
The [writing profiles](https://github.com/seikika/seikika/blob/main/docs/design/writing.md)
explain the per-file baseline and how to report a false positive.

Readers skim technical pages and paste sentences into translators and search. Make warnings and lookup entries understandable on their own. In a narrative, let the question and its answer work together.

| Instead of | Write | Why |
|---|---|---|
| A verb that makes software a person: “the report *names* the rule,” “the check *asks* whether,” “`doctor` *says*” | The observable action: “the report *lists* the rule,” “the check *fails when*,” “`doctor` *prints*” | The reader needs to know where to look and what appears there. |
| “X, not Y” or “not X but Y” when nobody suggested Y | The positive statement: “Seikika runs the tool you already use.” Keep a contrast only when a reader is likely to assume Y. | An invented contrast reads as rhetoric, and a reader has to work out which half is the claim. |
| A bold run-in label in a paragraph: “**Availability.** The engine…” | A heading, a list item, or a sentence that names the topic: “The change engine is available in…” | Run-in labels do not appear in the page outline or the sidebar, and screen readers announce them as emphasis. |
| Sentence fragments: “Facts only.” “Then the gate.” | A full sentence with a subject and a verb. | A fragment depends on the sentence before it, so it fails when read alone or translated. |
| Chains joined by semicolons, colons and parentheses | One sentence per idea. Use a list for three or more parallel items. | Each extra clause postpones the point and makes the reader hold more in mind. |
| Project shorthand: decision ids, “S4S”, “the box”, “jig”, an internal file name used as a noun | The term a newcomer would search for, with a link to the definition. | Public readers do not have the repository's history. |
| Filler and hype: “simply,” “very,” “powerful,” “seamlessly,” “out of the box,” “in order to” | The fact the word stands in for, or nothing. | Filler adds length without information, and “simply” tells a reader who is stuck that the step should have been easy. |

The `plain-words` rule in the [site scorecard](https://seikika.com/concepts/scorecards/#this-site) flags the filler words. The other patterns need a reviewer: the Open Code Review checklist for docs pages, compiled from this guide, asks for them on every pull request.

## Structure pages around a reader's question

| Page type | Question | Include |
|---|---|---|
| Tutorial | How do I learn this? | A small worked example, a starting state, checkpoints, a deliberate mistake when useful, and a result. |
| How-to guide | How do I finish this task? | Prerequisites, steps in order, expected results, and recovery for common failures. |
| Reference | What does this field, command, or endpoint do? | Accepted inputs, defaults, output, errors, and links to the schema or implementation. |
| Explanation | How does this work? | A concrete example, the underlying model, and the reason it matters. |

Start with the outcome or answer. Use descriptive link text and add links where readers need a prerequisite or a next step. Keep one canonical procedure per task. Preserve existing routes and heading links when moving content. Use root-relative links such as `/start/quickstart/` within the site.

## Show when a capability is useful

An engineer arriving from search should be able to tell whether the page fits their situation, what they can verify, and what decision follows. Choose the form that fits the question.

| Reader’s job | What to publish | How to review it |
|---|---|---|
| Choose a starting point | Name the situation, the outcome, and the cost of entry. Put distinct routes side by side when the choice changes what a reader must install or operate. | Follow each route from the landing page. Can someone distinguish a local check, a saved snapshot and a permissioned live read? |
| Learn or complete a task | State the starting state, role and prerequisites. Pair the decisive step with its expected result and the next action if it differs. Label a worked example and name its fixture or environment. | Run the changed steps from that starting point. Check the named field, exit status or visible result and one relevant failure. |
| Look up an interface | Lead with the operation or field, the version it describes, and where to get the contract for the caller’s installation. Link a how-to for setup. | Compare the entry with the implementation, generated help, schema or shipped package at the stated revision. |
| Understand or challenge a claim | Trace a concrete input to an observable result. Identify limits, competing explanations or who has authority to act. | Check the deciding fact in a fixture, implementation, study or decision record. Attribute research results to the population and conditions studied. |
| Compare alternatives | State the team’s existing alternative, the difference that could change its choice, and a small evaluation using the same input. Link primary evidence for both products. | Separate measured comparisons from proposed pilots. Explain when keeping the existing tool serves the team. |
| Explore a demo | Say whether the reader is looking at live data, a published snapshot or a fixture. Give a specific place to look, what to inspect and how to interpret an empty or incomplete result. | Open the named view with the stated permissions. For changing data, check the field or source the reader can inspect rather than promising a particular current score. |

Use a table for a lookup, an ordered diagram for a transformation, and a screenshot when the reader needs to recognize part of the interface. Put the deciding fact in text and identify where the visual came from. Preserve working examples and deep links when revising a page that already answers its reader’s question.

The [connector publishing standard](https://github.com/seikika/seikika/blob/main/docs/design/connector-field-guides.md) and [package publishing standard](https://github.com/seikika/seikika/blob/main/docs/design/package-field-guides.md) extend these criteria for listings. Both require at least two supported uses. A single-purpose procedure can finish when the reader has verified its one outcome.

## Publish reference pages

Add a lookup for an interface to [Reference](/reference/) and link it from the guide that introduces the task. Organize the reference by the interface a reader calls. Use stable heading links for individual operations, commands, or tools. State the version or source revision and say where to find the contract for a running portal or installed package.

Generate signatures, command flags, and schema fields from the code that implements the interface. Use the site's standard headings, tables, and code formatting for references it renders. Link to generated Rustdoc and the npm package READMEs for release-specific SDK contracts. Keep examples that teach a task in Guides and use short examples in a reference when they clarify an input, output, or failure.

## Make examples verifiable

1. Name the version or source revision, tools, operating system or shell, working directory, and permissions when they affect the outcome. Use the generated pins in [Install Seikika](https://seikika.com/start/install/) and the package references for current installation instructions. Pin a fixed release in an example when reproducing its exact behavior requires that release.
2. Use small, copyable, language-tagged code blocks. Separate commands from output. Keep each command line within 100 characters and each command, with its continuation lines, within 160. Shorten a command before wrapping it: drop flags that repeat a default, put a long value in a variable, or split a pipeline into steps. Then break at a space with a trailing backslash, one flag per line. The `short-commands` rule checks both limits in `sh`, `bash`, `shell`, `zsh`, `console` and PowerShell blocks. Name the terminals explicitly if a service needs to keep running. Label placeholders and supply safe example values.
3. Show what success looks like and what to do if the most likely step fails. Teach in fixtures or a disposable checkout. Explain data changes and add cleanup steps when needed.
4. Run new or changed examples from the stated starting point. Record the command, version, result, and any limits in the pull request or [research log](https://github.com/seikika/seikika/tree/main/docs/research-log).
5. Set `availability.requires` for a guide that depends on a release capability. Connector and package guides inherit their corresponding requirement from the route. For a section on a shared page, use `AvailableDocs` with the same requirement. A Stable build includes the material once the public release contains its required artifacts. Link to the release, schema, source, or acceptance test that supports the claim. Use clearly fake secrets and keep real credentials out of commands, logs, screenshots, and commits. [Documentation publishing](https://github.com/seikika/seikika/blob/main/docs/RELEASING.md#publish-stable-and-next-documentation)
6. Put a command in a Markdown code span or block. In a card written as HTML in an MDX page, write `<code>{'seikika report --title "Weekly"'}</code>`. Without the braces its straight quotes turn into curly ones, and the command a reader copies fails.

## Write for accessibility

Use heading levels in order, meaningful headings, and links that make sense on their own. Give informative images useful alternative text. Describe the outcome in text when an image, color, or icon shows status. Put long commands in code blocks and keep tables narrow. Check the rendered page at a narrow width and make sure readers can reach links and copy examples with a keyboard.

## Review a change

- Can the intended reader find the page and tell whether it applies to their version?
- Can they follow the route without opening an internal design document or guessing a command?
- Do commands, sample output, and links match the current product?
- Does the page explain unusual terms, likely failures, and what success looks like?
- Did the docs build, link checks, and [site scorecard](https://seikika.com/concepts/scorecards/#this-site) pass? Check prose and task completion by hand as well.

## Write a README

A README helps someone arriving through GitHub or a package registry decide whether the project or component serves their task. Apply this guide's voice, reading-level, accessibility, and example rules.

| README | What readers need first |
|---|---|
| Repository | What the project does, who it helps, and how to reach a first result. Link to installation, version guidance, contribution, help, and the license. |
| CLI or connector | The binary name, its job, and how to get a compatible build. For a connector, name the source, required access and records. List at least two distinct uses before the labeled worked example. Give a reader decision and supporting evidence for each use. Link to setup and verification. |
| Library or package | What it provides and who should use it. Identify internal components, support limits, and the entry point for API, configuration, or adoption instructions. |
| Example or experiment | What it demonstrates, its status, and where to find the fixture, reproduction procedure, or result. Say when credentials or another service are required. |

Put the reader's first decision before architecture, decision history, and long lists. Link to the canonical procedure when it already teaches the task and shows a result. Include a short command when it gives the reader a useful check from the stated starting point.

Use relative links between files in a checkout. For a README published on its own, link to public docs, the matching package API reference, or repository files at a ref that contains them. Check the GitHub rendering and package links, including from the packaged copy. When changing a Rust package README, use `cargo package --list -p <crate>` from the workspace root to confirm it ships. Replace `<crate>` with the package name from its manifest.

These standards draw on role and task organization from Backstage and Diátaxis, worked examples from React, and plain-language and accessibility guidance from Google, Kubernetes, and W3C. [Backstage style guide](https://backstage.io/docs/contribute/doc-style-guide/), [Diátaxis](https://diataxis.fr/), [React's documentation redesign](https://react.dev/blog/2023/03/16/introducing-react-dev), [Google voice and tone](https://developers.google.com/style/tone), [Google procedures](https://developers.google.com/style/procedures), [Kubernetes style guide](https://kubernetes.io/docs/contribute/style/style-guide/), [W3C writing for accessibility](https://www.w3.org/WAI/tips/writing/), [W3C reading level guidance](https://www.w3.org/WAI/WCAG22/Understanding/reading-level.html).
