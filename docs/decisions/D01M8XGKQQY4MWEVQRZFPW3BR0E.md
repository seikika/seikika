---
id: D01M8XGKQQY4MWEVQRZFPW3BR0E
decided: 2026-12-03T18:00:00Z
---

# A kind declares what readers see first, and grids follow the common column-menu conventions

## Decision Outcome

This builds on [one collection view per list](./D01M8X97VNP9RWQ2N9CD8XBG9RP.md).

- **Display hints in the manifest.** A kind may declare `display`: a `summary` text field, up to
  eight `facts` (a field name, or a field with a `label` and `unit`), and a `groupBy` field. The
  facts are shown on each entity's card, as the grid's default columns, and in a strip at the top
  of the entity's page. `seikika validate` rejects a display that names an undeclared field, lists
  a field twice, or summarises with a non-text field (`xref.display`). The report publishes each
  kind's field types and descriptions beside its display. A kind without `display` shows its first
  four numeric or yes/no fields.
- **Readers override, per kind.** A kind's grid keeps the reader's columns, grouping, filter and
  sort. Its cards follow the same view: the grid's filter narrows them, and its visible field
  columns, in order, are the facts they show.
- **Column menus and a filter builder.** Every grid header has a menu to sort, filter, group, move,
  pin and hide that column, as in the common data grids. A filter is a list of conditions
  (column, comparison by the column's type, value) joined by all or any. Group rows show their row
  count, and the current grouping shows as removable chips.
- **The rail lists kinds.** Each side's kinds, by kind group and with counts, sit under its Catalog
  item: collapsible, filterable past ten, open inside that catalog.
- **An assessment page separates its parts.** Subject (linked to its catalog page), verdict and
  criteria, evidence, then the rubric and the independent review; the meta-standards that rate the
  record close the page on their own band.

The explorer's cascade-select property filter (D01M8TTFW0T8VQJPAX7NJAGEJG2) stays for filtering
across kinds; one filter model for both is open.

## More Information

See [kind display](../design/kind-display.md).
