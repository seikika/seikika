---
id: D01MAREVH5MTEBPXNMQQKYZGRV9
decided: 2026-12-26T06:20:00Z
---

# A team says what it is for and how to reach it

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request.

**Problem.** The reserved `Group` kind had no field for a team's purpose or address. A catalog imported from
Backstage lost both, and an operator could not add them, because a binding of `Group` declares no fields. In the
[comparison of the two portals](../audits/portal-and-backstage-2026-12-26.md) a reader could learn whom to ask
in Backstage but not in Seikika.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Which fields? | `description`, `email` and `links`, all optional. They are additions, so no portal has to change |
| Whose address is `email`? | The group's shared one. It has no `contact` facet, unlike a person's, because it is there to be used by others |
| What about chat, on-call and other channels? | A `links` entry with a title. The core names no vendor |
| Who fills them? | The Backstage package from `metadata.description`, `spec.profile.email` and `metadata.links`. Another connector's binding maps its own |

## Considered Options

**Alternatives.** Fields in the Backstage package's own namespace would leave every other portal without them.
A `contact` object with a type for each channel would repeat what a titled link already says.

## Confirmation

**Reopen** when a team's address must be hidden from some readers of the team's page.
