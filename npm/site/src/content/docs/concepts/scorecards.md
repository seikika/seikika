---
title: Scorecards
description: Understand how rules become levels and how a baseline catches regressions.
---

A scorecard groups rules for one kind of catalog entity, such as a repository or a document. If a repository passes every bronze rule and fails one silver rule, its level is bronze. A level requires every rule at that level and below to pass.

Some scorecards rate the work. Others rate those scorecards. The report marks them differently, so a gold medal on a rule is not read as a pass for the page that rule checks. [Standards and meta-standards](/concepts/standards-and-meta-standards/)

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

A **baseline** is a saved results file. The **ratchet** compares a new report against that file. It catches newly failing rules, growing evidence or numeric measures, a drop in level, and new entities below the scorecard's minimum level.

In CI, use `--ci` to catch regressions and a stale or missing baseline. For a reviewed improvement, use `--update` and commit the new baseline. A rule can be unknown because you explicitly skipped its connector. The ratchet ignores those skipped inputs when checking regressions. An unknown result from a connector that ran can fail `--ci` or `--update`. See [Gate pull requests](/operators/ci/) and the [CLI reference](/start/cli/) for command options.

## This site

The `maintainer-site` scorecard checks each page in the [repository report](/demo/report/).

| Level | What the checks require |
|---|---|
| Bronze | A title, description, working local link targets, no credential-shaped strings, and no install or version claim older than the previous release |
| Silver | A visible page in the sidebar, and shell examples short enough to read without scrolling |
| Gold | A title distinct from every other page, and none of the filler words the [style guide](/maintainers/writing/#write-plain-sentences) lists |

The [documentation style guide](/maintainers/writing/) describes the checks authors do by hand, such as running examples and reviewing prose.
