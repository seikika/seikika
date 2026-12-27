---
id: D01M8X97VNP9RWQ2N9CD8XBG9RP
decided: 2026-12-03T14:00:00Z
---

# The report's rail mirrors standards and meta-standards, and every list is one collection view

## Decision Outcome

This refines [the desktop-first shell](./D01M8WNGJV4QYBRY621KEVSM8DA.md). There, standards and
meta-standards were two entries in one rail group. Now the separation runs through every list a
reader browses.

- **Two mirrored groups.** Under Report are Overview and the Catalog, which holds the work's kinds
  only. Standards lists Tracks, Campaigns, Scorecards, Rubrics and Assessments. Meta-standards
  lists Health, then the same collections in the same order, each at the same address with
  `?role=meta`. Accessible names keep the "Meta-" prefix. A collection with
  nothing in it is hidden, except the standards' Assessments, which explains how to start.
  Actions and Comparison appear only when the portal has them.
- **Every entity has one home.** Meta kinds (scorecards, rules, kinds, fields, declared
  connectors, rubrics, assessments, tracks, campaigns) live in the meta-catalog, not the catalog.
  A kind with its own list page (Track, Campaign, Rubric, Assessment) opens that page from the
  catalog, and `catalog/<kind>` redirects to it. There is one campaigns page: the old campaign
  picker and the catalog's campaign list are gone.
- **A collection's side is its scorecards' role.** A track or campaign is meta when every scorecard
  it holds is a meta-standard. A rubric is meta when the kind it judges is part of the portal's
  model. An assessment takes its rubric's side.
- **Health is the meta home.** It gives a verdict on how well the install keeps its own standards,
  one tile per part of the model, then the meta-standards furthest from their top level.
- **One collection pattern.** Kinds, tracks, campaigns, scorecards and rubrics are each a
  `CollectionView` from `@seikika/ui`: a search, the list's own filters, and cards or a grid.
  `?view=grid` is in the address, and the reader's choice is remembered per list. Kinds that no
  scorecard rates come after rated ones and are quieter. Kinds with no entities fold into one
  sentence.
- **One meta visual language, by shape.** The `.sk-meta-surface` class, a double line on the tint,
  marks every card or panel about the standards themselves, beside the framed-ladder mark. The
  tokens `--color-meta` and `--color-meta-bg` name the muted ink and the tint for that use. They
  are deliberately not a hue: a meta color would collide with the medals and with judged purple
  (report-ux §7). The labels in the meta group drop the "Meta-" prefix because the group heading
  and its mark carry the role.

## More Information

See [the design system](../design/design-system.md) and [report UX](../design/report-ux.md).
