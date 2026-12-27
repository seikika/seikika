---
id: D01M91JC11SHN4M9K4K4T60AV3Q
decided: 2026-12-04T22:03:00Z
---

# Group, User and Action are reserved: ownership and access primitives

## Context and Problem Statement

This names three of the [reserved kinds](./D01M91JBXQ58ZQ5ECCKPE4DJB9W.md). It builds on [ReBAC with
OpenFGA](./D01M7TCJ31Y0000000000000000.md) (D7), [owners are teams](./D01M7TCJ3220000000000000000.md)
(D11), [ownership counts only when CODEOWNERS backs it](./D01M7TCJ3280000000000000000.md) (D17),
[OpenFGA runs in the container over the tuple view](./D01M7V8P2VN0000000000000000.md) (D38) and
[federated actions](./D01M86BY3YQX3SA1W99QXF1QA1H.md). The design is
[reserved-kinds.md](../design/reserved-kinds.md) §3.

**Problem.** Ownership and permissions are core behavior, but the kinds they rest on were each
portal's own. Five example portals declared `Group` and `User` with different fields, and every
portal with authorization hand-wrote the same membership tuples. The org structures the federation
examples model (hierarchies, matrices, guilds, Team Topologies, holacracy circles) could not be
expressed by a flat `Group` with a member list. Actions had no entity: the UI invented their ids.

## Decision Outcome

**Decision.**

| Kind | Id | Fed by | Fields and relations |
|---|---|---|---|
| `Group` | `group:<slug>` | Connectors the portal binds | `title`; `type` (`leadership`, `division`, `function`, `stream-aligned`, `platform`, `enabling`, `complicated-subsystem`, `community`, `acquired`, or another word); `parent` → Group, the reporting line; `members`, user logins; `memberGroups` → Group, groups whose members also belong (a guild's squads); the interaction relations `collaboratesWith`, `consumes` (x-as-a-service), `facilitatedBy`, `dottedLineTo` and `reportsTo` → Group; `externalIds`, such as `github:acme/payments` |
| `User` | `user:<login>` | Connectors the portal binds | `name`, `email` (facet `contact`), `externalIds`; `memberOf` ← Group.members |
| `Action` | `action:<portal>/<name>` | The core, from `actions` and federated offers | `name`, `kind` and `actsOn` → Kind, `scope`, `description`, `owner`, `permission`, `approval`, `executor`, `verified`, `inputs`, `preconditions`, `entities` |

| Question | Answer |
|---|---|
| Why the word group? | It is the OpenFGA type, the SCIM record and every `owner: group:…` already written. A group can be a team, a division, a guild or a circle; `type` says which |
| How does a portal feed `User` and `Group`? | It binds them: a kind entry with the reserved name and no `fields`, giving `identityFrom`, `sources` and `map`. Several connectors may feed one kind, as a SCIM directory and GitLab groups do. Fields beyond the core's go in a namespace (`kindExtensions`) |
| Which tuples does the core emit? | When the portal's authorization model has the types: `user:<login>` `member` of each group that lists it; `group:<child>#member` `member` of its `parent` and of each group whose `memberGroups` names it; and `group:<g>` `owner` of each entity whose ownership is verified or inferred (D17), when that entity's type defines `owner`. Portals stop writing these emits. Interaction relations emit no tuples: a dotted line or a service grants nothing until a model says so |
| Who may run an action? | Unchanged: the action's `permission` on the target entity, checked at preview and again at dispatch. No `action` type in OpenFGA yet |
| What do the pages show? | A group: what it owns and how that is doing, who is in it, and what membership grants. A user: their groups, what they own through them, and what they may do. An action: what it does and to what, who may run and approve it, its runs when served, and how well-made it is |
| What breaks? | `seikika init`'s catalog and the five example portals that declare `Group` or `User` (reference-portal, acme-live, nested-monorepo, federated-storage, federated-actions/gitlab-org). They delete those declarations and their membership emits, and bind their connectors instead. `githubTeam` becomes an `externalIds` entry, and CODEOWNERS ownership authority matches a group by its `github:` external id |
