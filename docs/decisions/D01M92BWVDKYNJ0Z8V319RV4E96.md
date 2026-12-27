---
id: D01M92BWVDKYNJ0Z8V319RV4E96
decided: 2026-12-05T08:00:00Z
---

# Verdicts quote their evidence, and the quotes are checked verbatim

## Context and Problem Statement

This adopts the evidence quotes of §3.1 and §3.2 of the
[clean-room assessment design](../clean-room-assessments.md). It builds on
[judgement is pushed](./D01M7WHQA9G0000000000000000.md) (D79) and
[assessments are scored](./D01M7WJVW700000000000000000.md) (D80). The design is
[assessment-trust.md](../design/assessment-trust.md) §3.

**Problem.** A reason could cite a file that exists and still misstate what it says. Citation checks
proved the file was there, not that the verdict read it. A reader had to open every file to tell a
checked verdict from a plausible one.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is a quote? | `{path, line?, text}` under a verdict: text copied from a repository file, and the line it was on |
| When does a quote hold? | The file exists inside the checkout and the text occurs in it verbatim (a run of whitespace counts as one space). A quote shorter than 8 characters locates nothing and doesn't hold |
| Why isn't `line` checked? | It locates the quote for a reader. Unrelated edits shift lines all the time; checking them would make every such edit rewrite assessments, against [leaving them stale](./D01M8VWHQNYQF2KWY07D1WS0X6V.md). An edit that removes the quoted text is one that may falsify the verdict, and that is what fails |
| Who checks? | `seikika assess check` refuses a current assessment whose quotes don't hold, as it refuses one that misses a criterion. A stale assessment is not held to its quotes: the change that made it stale may have moved them, and staleness already reports it. The workspace connector records `unverifiedQuotes` and `unquoted` on every Assessment |
| Which paths? | Relative to the checkout: the nearest directory with `.git` at or above the portal. A path that leaves it doesn't hold |
| Are quotes required? | Per rubric: `requireQuotes: true` makes a verdict with no quote invalid. Turning it on changes the rubric's version, so its assessments go stale instead of invalid |
| How are they scored? | `meta-assessment` gets `quotes-hold` at bronze, its ratcheted floor: no assessment may carry a quote that isn't where it says |
| What doesn't change? | Seikika calls no model (D79). Quotes say where to look; whether the text supports the verdict stays a judgement for a reviewer |
