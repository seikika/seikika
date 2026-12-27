---
id: D01MAR9PRQCEN49DJ3R5G8EBKBF
decided: 2026-12-26T04:30:00Z
---

# An `owner` field that holds a group or user id is the entity's owner

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request. It replaces one line of
[D01M8YT5VTWYKZC6QMYJVC8XTW3](D01M8YT5VTWYKZC6QMYJVC8XTW3.md), which left every `owner` field out.

**Problem.** A catalog imported from Backstage keeps its owners in `owner`, such as `group:default/payments`.
The entity view ignored that field and named the portal's operator as the owner of all 109 entities in the
[comparison's catalog](../audits/portal-and-backstage-2026-12-26.md). Three reviewers found it on their own.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Which field names the owner? | `ownership`, else an `owner` that is a `group:` or `user:` id, else the kind's owner, else the portal's |
| What does `source` say? | `owner`, a new value beside the existing ones |
| What if the group is not in the catalog? | It is still named. The page says that the name is not in the catalog |
| What if the reader may not see the field? | The view says that the owner is hidden. It does not name the kind's or the portal's owner instead |
| What about other text, such as a GitHub Action's publisher? | Still not used |

## Considered Options

**Alternatives.** Mapping `owner` to `ownership` in the Backstage package would fix only that package, and
`ownership` also carries a verification status that a Backstage catalog does not have. A setting per kind would
leave the wrong owner on screen until an operator finds it.

## Confirmation

**Reopen** when a real catalog has an `owner` field with a group id that means something other than ownership.
