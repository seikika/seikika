---
title: Scorecards
description: Understand how rules become levels and how a baseline catches regressions.
---

A repository passes every bronze rule and fails one silver rule. What level has it earned? Bronze. A **scorecard** groups the rules for one kind of catalog entity and arranges them into levels. A single failure blocks that level and all higher levels.

Now suppose the rule needs a field that’s missing from the report. If Seikika can’t evaluate the rule, its result is **unknown**. That holds back the level only if every rule at that level is unknown. Read the missing results alongside the medal before you decide whether to ship.

Check what earned the medal. A rule can earn gold for the way its author wrote and tested it while the page it checks still fails. [How standards are scored](/concepts/standards-and-meta-standards/)

Each rule declares a check and can explain why the rule matters, what evidence to report, and what to fix. For example, the starter's `links-resolve` rule checks whether a Markdown file links to files that exist. If it fails, the report lists the missing paths.

| Result | Meaning |
|---|---|
| Pass | The available facts satisfy the rule. |
| Fail | The facts show a problem. Use the evidence to find it. |
| Unknown | The check could not finish, for example because a tool did not run. Treat the result as incomplete. |
| Skipped | The scorecard does not apply to this entity under its conditions. |
| Waived | A recorded decision accepts this specific failure. The report still shows its evidence. |

For a concrete case, compare a script that fails ShellCheck with one that fails formatting. The package reports these rules separately so the developer can choose between editing a risky declaration and applying the formatter. [See the two fixture results](/packages/shell/example/)

Use a [campaign](/operators/standards/) to track a goal over existing scorecards. Use an [assessment](/operators/assessments/) when a criterion needs judgment from a person or agent.

## Check a scorecard at a lifecycle stage

Add `lifecycle: {draft: advisory, ci: required}` to a scorecard to show its existing rules during drafting and enforce them in CI. Rubrics use the same stage names. A single plan can show a deterministic broken-link finding alongside a reviewer's judgment about whether the linked example helps the reader finish a task. See [stage assignments and evidence fields](/operators/assessments/#require-a-judgment-at-a-lifecycle-stage).

## The ratchet

A **baseline** is a saved results file. The **ratchet** compares the scorecard's current results with that file so a team can prevent regressions while it pays down existing debt. See [Ratchets](/operators/ratchets/) for how the comparison works, how to configure it, and how to run it in CI.

## This site

The `maintainer-site` scorecard checks each page in the [repository report](/demo/report/).

| Level | What the checks require |
|---|---|
| Bronze | A title, description, working local link targets, no credential-shaped strings, and no install or version claim older than the previous release |
| Silver | A visible page in the sidebar, and shell examples short enough to read without scrolling |
| Gold | A title distinct from every other page, and none of the filler words the [style guide](/maintainers/writing/#write-plain-sentences) lists |

The [documentation style guide](/maintainers/writing/) describes the checks authors do by hand, such as running examples and reviewing prose.
