---
id: D01MATDRQ9F34EN78RY82SF650Y
decided: 2026-12-27T00:18:15Z
---

# A component keeps its relation to an API that Backstage does not have

## Context and Problem Statement

This is operator work, top-down, about a tool: the Backstage connectors and surface. It replaces one answer of
[D01MAT57XNBKS0HSB3F6JGJ3JEK](D01MAT57XNBKS0HSB3F6JGJ3JEK.md), that a relation to a missing API is dropped. It was
decided in a coding session and awaits the owner's review in the pull request.

**Problem.** Backstage leaves out an API whose definition it cannot load, and still relates its consumers to it. The
portal dropped those relations. An agent that migrated a public catalog asked who uses such an API and got nobody,
with HTTP 200, where Backstage names four. For that reason it would not switch the client.

## Decision Outcome

**Decision.** The Backstage and Git files connectors name the APIs that a component uses or provides and that the
source itself does not have, in `backstage.missing`. The surface serves those relations and `spec` entries when
`deployment` is set. An API that exists and that the portal hides from the caller is not named.

## Considered Options

**Alternatives.** Keeping the text of every reference is simpler, and would show the names of hidden APIs. A warning
in the log leaves the wrong answer in place.

## Confirmation

**Evidence.** On 18 public catalogs, explained differences fell from 80 to 50 of 4,505 requests and no new one
appeared. [Method and results](../../experiments/backstage-answer-key/README.md)

**Reopen** when a name in `backstage.missing` turns out to be one that a portal must hide, or when a page in Seikika
should list missing APIs too.
