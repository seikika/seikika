---
id: D01MASCTRJA9Z03WBTBWYJTVQFD
decided: 2026-12-26T14:42:00Z
---

# Seikika's own portal is where its pages are tried and reviewed

## Context and Problem Statement

This is maintainer work and about the box. The owner asked that the lessons from the
[comparison with Backstage](../audits/portal-and-backstage-2026-12-26.md) also serve Seikika's use of itself. The
details were decided in a coding session and await the owner's review in the pull request.

**Problem.** We improved the pages against invented catalogs and never opened our own portal as a reader. Its
pages took over a minute to open, its owner had no page, it had no documentation, and three pages were too
wide for a phone. The scorecards over `.seikika` could not show this, because they score its content and not
its pages.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Which pages? | Those marked `@entry` in the page inventory: where readers start |
| What gates? | A browser check in CI on this repository's real records: time to open, phone width, the owner's page, documentation and search |
| What is judged? | The `page-experience` rubric, by someone who did not build the page, on the running portal. It is advisory |
| Why not gate on the judgement? | Reviewers differ, and a review goes stale with every edit to its page. A fault that a program can find moves to the browser check instead |
| What does the portal itself gain? | A team page for its maintainers, and its handbook as documentation |

## Considered Options

**Alternatives.** A larger invented catalog in Storybook would find width and count faults, but not a slow
source or an owner without a page. Running a full design audit on every page change costs a panel each time and
stays for redesigns.

## Confirmation

**Reopen** when the browser check fails for reasons other than the pages, or when reviews repeat what it
already covers.
