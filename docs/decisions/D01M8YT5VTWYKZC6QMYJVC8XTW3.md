---
id: D01M8YT5VTWYKZC6QMYJVC8XTW3
decided: 2026-12-03T23:30:00Z
---

# Entity pages are built from one view model computed in the core, and shaped in four tiers

## Context and Problem Statement

This extends [kind display](./D01M8XGKQQY4MWEVQRZFPW3BR0E.md) and follows the precedent of
[one core definition of model kinds](./D01M8Y7GGW77FDT9PYVJ3GN129S.md).

**Problem.** The entity page, REST and MCP each work out on their own what to show about an
entity. The report UI decides the next level and its blocking rules in TypeScript, MCP shows
rule outcomes without them, and nothing says who owns an entity when it has no `ownership` field
or where its source lives. An operator who wants a different page has two choices: a few
`display` keys, or a code extension that rebuilds everything those keys did not cover.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where is meaning computed? | In the core. `seikika.com/view/v1` carries the owner, the location, the kind's display facts and each scorecard's standing with `provisional` checks and the next step. `GET /v1/entities/{id}/view` and the MCP `entity_view` tool serve it per caller; the report embeds the compact facts per entity as `views` |
| Who owns an entity? | Its `ownership` field, else the kind's `owner`, else the portal's owner, with the source named. A free-form `owner` field is not used: it often names someone else, such as a GitHub Action's publisher |
| Where does it live? | Its `sourceUrl` field, else `repositoryUrl` with `path`, else `path` inside the repository the portal's `repository` policy names (`{url, branch}`). Only `http` and `https` addresses are carried |
| How does an operator shape a page? | Four tiers, each adding to the last: inferred (nothing written), light `display` keys, a YAML page spec of sections and blocks with CEL values, and code (extension contract v2, `seikika ui eject`) |
| Who shapes which part? | Display follows definition ownership: core < the kind's package < each extension, only in its own namespace < the viewing portal's operator < code |
| Do rules need fix text? | Yes. A page cannot say how to improve without it, so `meta-rule` requires `fix` |
| Version skew between federated sources? | Deferred. It affects more than the view model and needs its own design |

The design, the order of work and the federation pressure test are in
[entity-pages.md](../design/entity-pages.md).

## Consequences

**Consequences.** Clients stop re-deriving next steps; reports from before `views` keep their
TypeScript fallback. A new reader of entity facts (a CLI, an agent plugin) reads the view rather
than the raw score.
