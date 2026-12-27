---
id: D01MAT57XNBKS0HSB3F6JGJ3JEK
decided: 2026-12-26T22:43:23Z
---

# The Backstage surface answers as the Backstage it replaces

## Context and Problem Statement

This is operator work, top-down, about a tool: the Backstage package, connector and surface. The details were
decided in a coding session and await the owner's review in the pull request.

**Problem.** We loaded 18 public catalogs into a real Backstage and into Seikika and sent both the same requests.
The surface gave a different answer to 1,197 of 4,505 for no reason that we could defend: references had another
namespace, annotations were missing, a relation to a missing owner was gone. After a first repair, three of three
agents that migrated a catalog still would not switch their clients. A script that compares `spec.owner` with the
short name in the file found nothing, with HTTP 200 and no error.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Whose references does the surface use? | With `deployment`, those of that Backstage, in every namespace and for people. Two accounts with one email both lead to the one person |
| How does `spec` spell a reference? | As the descriptor does, and with only the descriptor's keys. Filters and facets then match what they match in Backstage |
| Where does the spelling come from? | The connector records the form of each key (`name`, `kind:name`), never the name. The portal still decides who learns that an entity exists |
| What does the package keep? | All metadata and `spec` that no field holds, under `backstage`. Annotations and labels of people stay out, because they often hold directory ids |
| Does a relation to a missing or hidden entity stay? | Yes for an owner, system, domain, parent or dependency, because the field already names it. No for APIs, which only the relation names |
| May a token with the `read` scope use a surface? | Yes, with any method. The surface acts for it with a credential of the same scope. That credential itself still reaches no surface |
| What does a portal without `deployment` do? | It answers with full references, and filters accept short ones, because several Backstages spell one team differently |

## Considered Options

**Alternatives.** Documenting the differences was tried first. Each client then has to be read and changed before a
move, and a missed one fails without an error. Storing the text of each reference would restore the few that name a
missing API, but would show names that the portal hides.

## Confirmation

**Evidence.** After the change 4,421 of 4,505 answers are the same, 80 differ for a named reason and 4 are a
`system` written on a System. [Method and results](../../experiments/backstage-answer-key/README.md)

**Reopen** when a client that Backstage serves gets another answer for a reason not listed there, or when a portal
needs `deployment` for more than one Backstage.
