---
id: D01M91JBYV2Z4TGTJ6YQ1XVXJ61
decided: 2026-12-04T22:01:00Z
---

# Reserved kinds are open to extension and closed to destructive change

## Context and Problem Statement

This sets the rules for the kinds [the core reserves](./D01M91JBXQ58ZQ5ECCKPE4DJB9W.md). It
builds on [one kind, many owners](./D01M8W1HS7H5R80QYAAWY2MXASE.md), [a standard changes as a
rollout](./D01M8Y6R88YM6RZX1SENZPMASMH.md) and [a namespace's display belongs to its
owner](./D01M8Z270N9Z9DDGHZ40NDTXJJ7.md). The design is
[reserved-kinds.md](../design/reserved-kinds.md).

**Problem.** Packages and operators need to add to the kinds Seikika ships: more fields, more
sources, their own standards. If they could also remove a kind, remove or retype its fields, or
change what a page says about it, every package and every UI written against those kinds would
break in some portals and not in others.

## Decision Outcome

**Decision.**

| Change to a reserved kind | Allowed? | How, or what `seikika validate` reports |
|---|---|---|
| Add fields, sourced or computed | Yes | `kindExtensions` under a namespace the extension owns; CEL reads `entity.<ns>.<field>` |
| Feed more data into its entities | Yes | An extension's `map` rules. They can't create entities |
| Bind an identity source to `User` or `Group` | Yes | A kind entry with the reserved name and no `fields` ([D01M91JC11SHN4M9K4K4T60AV3Q](./D01M91JC11SHN4M9K4K4T60AV3Q.md)) |
| Relate one of your kinds to it | Yes | Declare the relation on your kind |
| Rate or judge it | Yes | Your own scorecards, rubrics, campaigns and waivers, with or without a meta-standards package |
| Show your fields on its page | Yes | The extension's `display`, for its own namespace |
| Declare it, or redeclare it with fields | No | `reserved.redeclared` |
| Close it (`extensible: false`) | No | Only its declaration may, and the core doesn't |
| A namespace named after one of its fields, `id` or `seikika` | No | `extension.namespace`, `extension.reserved` |
| Bind a connector to a core-fed kind (`Scorecard`, `Action`…) | No | `reserved.bound` |

**Seikika's own changes** follow the rollout every standard follows: expand, migrate, contract. A
new field comes first. The old one is marked `deprecated` for at least one minor release, and
`validate` warns about every rule, computed field and page spec that still reads it
(`reserved.deprecated`). It is removed only in a major release. A field's type never changes in
place: the new type gets a new name. Section ids of the pages Seikika ships for these kinds follow
the same rule.

**Pages.** An operator arranges a reserved kind's page (adds sections, reorders, hides) but does not
reword the questions Seikika ships, as a viewing portal arranges namespace cards without relabeling
them. The page layers are in [reserved-kinds.md](../design/reserved-kinds.md) §5.
