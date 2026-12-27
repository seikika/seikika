---
id: D01M91JBXQ58ZQ5ECCKPE4DJB9W
decided: 2026-12-04T22:00:00Z
---

# The core declares a small set of reserved kinds and owns their shape

## Context and Problem Statement

This supersedes the inference in [the core decides which kinds hold the portal's own
model](./D01M8Y7GGW77FDT9PYVJ3GN129S.md), and builds on [every portal has a meta
catalog](./D01M7TCJ3210000000000000000.md) (D10). The design is
[reserved-kinds.md](../design/reserved-kinds.md).

**Problem.** The kinds a portal uses to describe itself (Scorecard, Rule, Kind and the rest) are
ordinary kinds declared by the `meta-scoring` package. The core only inferred that a kind was one of
them from the records that fed it. A portal without the package had none of them, and a portal that
declared one itself changed what the data model and the UI took a scorecard to be. Owners,
membership and actions, which the core already relies on for permissions, had no shared kind at
all: each portal declared its own `Group` and `User`, and the UI invented ids for actions.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is a reserved kind? | A kind the Seikika core declares in every portal and whose shape it owns: its name, id prefix, the records that feed it, its fields, relations, model part and entity page. The core reads it, so its meaning can't vary between portals |
| Which kinds are reserved? | Thirteen. The portal's own model: `Portal`, `Scorecard`, `Rule`, `Kind`, `Field`, `PortalConnector`, `Rubric`, `Track`, `Campaign` and `Assessment`. The ownership and access primitives: `Action`, `User` and `Group` ([D01M91JC11SHN4M9K4K4T60AV3Q](./D01M91JC11SHN4M9K4K4T60AV3Q.md)) |
| Which are not? | Everything else, including `Waiver`, `Service`, `Repository` and `Forge`. Reasonable defaults for them ship as Seikika packages. A kind becomes reserved only when core code depends on its meaning; a useful default is not a reason. The list stays small on purpose |
| Where are they declared? | In the core, compiled into the binary, and added to every manifest before kind extensions fold. No package declares them, and a portal can't leave them out |
| What feeds them? | The model kinds come from the portal describing itself, in the same process that derives the portal, with no connector to declare. `Action` comes from the manifest's `actions`. `User` and `Group` come from the connectors the portal binds to them, because identity providers differ |
| What becomes of the inference? | `ModelPart` reads the reserved declarations. A kind is a model kind because the core declares it, not because of its feed |
| Does this break portals? | Yes, and that is accepted. A portal that declares a kind with a reserved name must delete it (or bind `User` and `Group`, see D01M91JC11SHN4M9K4K4T60AV3Q). The five example portals that declare `Group` or `User`, the example that declares `Portal`, the writing portal that declares `Assessment` and `seikika init`'s catalog change with this decision, without a migration path |

**What a portal may and may not change** is
[D01M91JBYV2Z4TGTJ6YQ1XVXJ61](./D01M91JBYV2Z4TGTJ6YQ1XVXJ61.md). **What stays in `meta-scoring`** is
[D01M91JBZYCJTWTDF6KFTVT5YPK](./D01M91JBZYCJTWTDF6KFTVT5YPK.md).
