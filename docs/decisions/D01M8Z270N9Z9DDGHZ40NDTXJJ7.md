---
id: D01M8Z270N9Z9DDGHZ40NDTXJJ7
decided: 2026-12-03T23:59:30Z
---

# Federated entity pages read per-viewer v2 view keys, and a namespace's display belongs to its owner

## Context and Problem Statement

This builds §8 of [entity pages built from one view model](./D01M8YT5VTWYKZC6QMYJVC8XTW3.md) for the
federation engine's output (`seikika-org`), and settles who may shape which part of a federated page.

**Problem.** A parent portal's page draws on entities that several portals report, under terms
that may be shared, aliased, distinct or colliding, with fields added by other teams' kind
extensions. The v1 view model names one owner and one level, so such a page hid who reported what,
who sets each bar, and what a team's namespace means. If any package could shape the whole page,
an extension's owner could relabel another team's fields.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where is a federated page built? | In the core, per viewing portal, from the engine's output (`seikika_api::view::federated`). For a restricted viewer the engine first runs without the hidden portals and everything composed through them (`seikika_org::evaluate_visible`), so no count, meaning, finding or score is computed from them. The result records the portals it leaves out, and the builder takes the viewer's hidden set from it, so a result computed with them can't be paired with a viewer who may not see them. The builder filters again by source path: a source is visible only when every portal on its path is |
| What if sources run different versions? | Each namespace card reads its definition from the entity's own sources and shows the version each runs. Another version of a scorecard gets its own entry (`name@2`, titled with its levels), so every level, next step and agreement is read against the definition that produced it, and sources are compared only when they run the same one |
| What does the view add? | Additive v2 keys: `term`, `sources`, `namespaces`, `reported` (per field, each source's value and `conflict`), `results` (per scorecard, each source's level and `agreement`), `findings` (about visible sources only) and `foreign` (an aliased source's own fields). `next` is computed from the primary source's rules, as for a lone portal |
| Who owns the entity on the page? | The term's steward when it has one (`owner.source: steward`), else the kind's owner, else the portal's. `owner.team` names the team whose portal reports the entity. Entity ownership across portals stays open (entity-pages.md §9) |
| Who may shape a namespace's card? | Its kind extension's owner, through `kindExtensions[].display` (`label` and up to eight `facts`, each one of the extension's own fields). `seikika validate` rejects a fact from another namespace or a prefixed path |
| What may the viewing portal set? | A top-level `display` with `focus` (its namespace first) and `namespaces.order`/`hide`. It arranges cards; it does not relabel them. A hidden focus is rejected |
| Which blocks show it? | `term-note`, `namespaces`, `facet`, `findings` and `sources`, in the `guide` template. Each requires its v2 key, so a lone portal's page does not change. `standings` says whether sources agree; `next-steps` names each scorecard's owner. A distinct or colliding term the viewer sees only one definition of reads as that portal's own kind |

## More Information

**Not decided here.** `freshness` (the scenarios have no clock), a `facets.<kind>` display key for
an aliased source's fields, and version skew between sources, which affects more than the view
model and gets its own design.
