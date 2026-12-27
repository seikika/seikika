---
id: D01M99MSSYG6AVHB0KMES4WRTK9
decided: 2026-12-08T02:00:00Z
---

# A kind can declare that it holds records about the standards (`role: meta`)

## Decision Outcome

**A kind may set `role: meta` when its entities are records about the portal's standards rather
than the work, such as waivers and findings. A scorecard on such a kind is a meta-standard, and
readers list the kind in the meta-catalog. Every reserved kind is meta whatever it says: the model
kinds, and `Action`, `User` and `Group`, which hold who may act on the portal. The
default is `standard`. The kind stays unreserved: the core does not depend on its meaning.**

This extends [reserved kinds](./D01M91JBXQ58ZQ5ECCKPE4DJB9W.md), which keeps `Waiver` and other
useful defaults out of the core.

## Decision Drivers

1. **Problem.** `meta-scoring` declares `Waiver` and `Finding` and rates them with `meta-waiver`
   and `meta-finding`. Only the ten reserved model kinds made a scorecard a meta-standard, so those
   two cards were listed with the operator's own standards, counted in its standards index and
   overview, and their kinds sat in the work's catalog. An operator who added three standards saw
   five, two of them about the meta package.
2. **Declared, not inferred.** The reserved-kinds decision dropped inference from what feeds a kind;
   reading `identityFrom: [connector:seikika]` would bring it back. The package that defines the
   kind knows what it holds and says so in one field.
3. **Not reserved.** Reserving `Waiver` and `Finding` would make the core own their shape, which
   the reserved-kinds decision rejects for useful defaults. A fork of the package can rename or drop
   them and keep the classification by keeping the field.
4. **One meaning everywhere.** The report's scorecard `role`, its kind marks, the meta-signals
   rollup, `seikika meta` and the UI's `kindRole` all read the same set: every reserved kind plus
   the kinds that declare `role: meta`. An operator lists `Action`, `User` and `Group` beside the
   model in the meta-catalog, even at zero entities, rather than among the work.

## Confirmation

Guarded by `.seikika/guards/reserved-kinds.yaml` (`package-meta-kinds-are-meta`, `meta-scoring-cards-are-meta`).
