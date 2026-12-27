---
id: D01M8WNGJV4QYBRY621KEVSM8DA
decided: 2026-12-03T10:05:00Z
---

# The report is a desktop-first shell: rail, scope tree, explorer in a side sheet

## Decision Outcome

The portal and the published report share one shell (`AppShell` in `@seikika/ui`). An ink brand bar
carries the mark, the portal title and the explore buttons. A rail beside the page, from 1100px,
holds the report's views in three groups (Report, Standards, Evidence) and then the scope.
Below 1100px the rail becomes a scrolling row and the scope opens in a sheet.

- **Scope is a tree.** The federation's sources, with their parents, are a `ScopeTree` whose
  counts are entities and whose unavailable sources say so. A small hierarchy starts fully open; a
  large one opens two levels and the path to the selection, and offers a filter from ten scopes.
  The scope select in the explorer bar is gone.
- **The explorer is a side sheet.** Explore catalog (or federation) and "Explore this page's N
  entities" open the federation explorer in a modal side sheet over the page. It no longer sits at
  the top of every page. Choosing an entity closes the sheet and navigates.
- **Standards and meta-standards are separate places.** When a report has both, the rail lists
  Standards and Meta-standards as separate entries. The meta index (`scorecards?role=meta`) has
  its own introduction for operators. The overview puts the standards that need attention in its
  main flow and the meta-standards in a separate panel after them. Group comparisons count work
  entities only. This refines [different marks](./D01M8VJY642P77N0NA8YQFRPZVC.md) from a badge to
  an information hierarchy.
- **Groups are compared.** The overview's "How groups compare" ranks owners, sources or kinds by
  their entities' weakest levels, weakest first by default.
- **Prose has a measure.** Running text stops at 68 characters; tables and charts take the width.

## More Information

See [report UX](../design/report-ux.md), [the personas](../design/report-personas.md) and
[the design system](../design/design-system.md).
