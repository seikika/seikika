# Kind display: what readers see first

*Status: decided 2026-12-03 (D01M8XGKQQY4MWEVQRZFPW3BR0E). This document is about the box: how the
report shows the facts that tools and connectors put on entities. It extends
[report UX](./report-ux.md) §8 and [the design system](./design-system.md). Entity pages build on
these keys, and add the page keys `template`, `about`, `relations`, `questions` and `hide`: see
[entity-pages.md §4.1](./entity-pages.md#41-light-keys-tier-1) (D01M8YT5VTWYKZC6QMYJVC8XTW3).*

---

## 1. Conclusion

A kind's page should answer "what matters most about each of these?" without opening each entity.
The answer belongs to whoever owns the kind's meaning, so it lives in the manifest beside the
fields. Readers can still reshape the grid, and their choice also shapes the cards.

| Surface | Shows | Comes from |
|---|---|---|
| **Card** (a kind's page, cards view) | Name, id, summary, a level per scorecard that rates the kind, then up to six facts | `display.summary`; the grid's visible field columns, in order, which start as `display.facts`; the grid's sort, which starts as `display.sortBy` |
| **Grid** (a kind's page, grid view) | Name, then a level column per scorecard (first four visible), the featured facts, and every other field as a hidden column | `display.facts`, then each field's declared type; `display.groupBy` is the first grouping and `display.sortBy` the first sort |
| **Entity page** | A row per featured fact beside its spread across the kind, which way is better, and the thresholds the entity's scorecards set on it (D01M90WK6MM7DHQVM0M2JER7VBE) | `display.facts`, with `better`; the scorecards' checks |
| **Assessment page** | The subject's summary, facts and levels, linked to its catalog page | The subject kind's `display` |

```yaml
kinds:
  - name: Crate
    display:
      summary: description            # a text field under the name; the default
      facts:                          # at most 8, most important first
        - {field: codeLines, label: Code, unit: lines}
        - {field: linePercent, label: Line coverage, unit: "%"}
        - {field: testsPerKloc, label: Tests per 1k lines}
        - {field: maxComplexity, label: Highest complexity}
        - {field: unwraps, better: lower}  # which way the value improves
        - {field: docCoverage, label: Public API documented, unit: "%"}
        - {field: reviewState, label: Design review}
      # groupBy: a low-cardinality field, such as a command's layer (a crate has none)
      # sortBy: -codeLines               # the first sort; a leading `-` puts the largest first
```

`sortBy` names the field cards and the grid first sort by, as the reserved `Language` kind sorts by
`-share` so a reader sees the largest language first. Left out, cards keep the level order and the
grid its name order. A kind no scorecard rates lists its siblings beside an entity page in that order too.

`seikika validate` rejects a display that names a field the kind does not have, lists a field
twice, features an object (which has no one value to show), or uses a non-text field as the summary
(`xref.display`). An extension field is named with its namespace, such as `ci.coverage`. The report publishes each kind's
field types and descriptions with its display, so a grid can sort numbers as numbers and offer the
right filter comparisons. A kind without `display` shows its first four numeric or yes/no fields. `better` (`lower` or `higher`, as comparative rules say it) tells an entity page which way a
fact improves. Left out, the page infers it from scorecard checks that compare the field with a
number, and shows none when they disagree or there are none.

## 2. The big question, for crates

What should an owner or reviewer see about a crate before opening it?

| Question | Fact | Why it leads |
|---|---|---|
| How big is it? | Code lines | Size explains most other numbers and sets review effort. |
| Is it tested? | Line coverage, tests per 1k lines | Coverage measures what ran. Test density catches a crate whose coverage comes from another crate's tests. |
| Where is the risk? | Highest complexity, unwraps | The two strongest predictors of the `maintainer-rust` failures: one huge function, or panics on bad input. |
| Can others use it? | Public API documented | A crate is a contract; undocumented public items are the contract's gaps. |
| Has someone judged its design? | Design review (fresh, stale, missing) | The only agent-judged fact; a stale review means its verdict may no longer hold. |

The levels on each card already say *whether* the crate meets its standards. The facts say *why*,
so they favour the measures the scorecards read. The other 31 kinds in Seikika for Seikika answer
the same question in their YAML under `.seikika/standards/` and in the packages that declare them.

## 3. Options considered

| Option | For | Against | Verdict |
|---|---|---|---|
| **A. Manifest display hints** (chosen) | One place, versioned with the fields; validated; travels with packages and federation | Needs a schema change | Adopted |
| B. Reader-only column choice | No schema change | Every reader starts from an arbitrary column set; nobody owns "what matters" | Kept as the override |
| C. UI extension per kind | Full control | Code per kind; most kinds need only a field list | Still available for custom fields (the field extension point) |
| D. Infer from scorecard rules | No authoring | A rule reads many fields; inference picks noise, and unscored kinds get nothing | Used only as the fallback for kinds without display |

## 4. The grid's controls follow the common data-grid conventions

Each column header has a menu button (⋮). It sorts ascending or descending, clears the sort, opens
the filter on that column, groups by the column or stops, moves the column left or right among
the visible ones, pins it, and hides it. A header click still sorts, and dragging a header still
moves it. Above the grid sit **Columns** (show, hide, move, pin and group from one list), **Filter**
(a condition builder: a column, a comparison chosen by the column's type, a value picked from the
column's values when there are few, joined by *all* or *any*), the chips of the current grouping
with a remove button each, and the row count. Group rows show their row count.

The grid keeps the reader's columns, grouping, filter and sort per list in local storage. On a
kind's page, cards follow the same view: the filter narrows them, and the visible field columns
are the facts they show.

| Product (secondary: vendor docs, not re-read in this session) | Column menu | Filter | Grouping |
|---|---|---|---|
| AG Grid | Per-column menu: pin, autosize, group by, choose columns | Per-column filters and an advanced builder | Row groups panel with chips |
| MUI X Data Grid | Per-column ⋮ menu: sort, filter, hide, manage columns | Filter panel: column, operator, value; and/or | Pro feature, grouping chips |
| Backstage catalog | Columns fixed per page in code | Sidebar pickers per field | None |
| Port | Table view per page: columns, group by, filter, sort, saved per view | Rule builder: property, operator, value | Group by a property |

The explorer's property filter keeps its cascade-select chips (D01M8TTFW0T8VQJPAX7NJAGEJG2): it
filters across kinds, where columns are not known in advance. Bringing both onto one filter model
is open (§6).

## 5. The rail and the assessment page

The rail lists each side's kinds under its Catalog item: a disclosure with the count, a filter when
there are more than ten, and the kinds by kind group with their entity counts. It opens by itself
inside that side's catalog and otherwise remembers the reader's choice. On narrow screens the
rail is a tab row and the kind page keeps its picker. Kinds holding tracks, campaigns, scorecards,
rubrics or assessments are left out of the list: each has its own rail item, so the rail names it
once (D01M8Y7GGW77FDT9PYVJ3GN129S).

A federated report's kind page is the same cards and grid. A Source column, which can be grouped
and filtered, names where each entity came from. A source picker keeps the choice in the
address. Cards name the source when the kind spans more than one.

An assessment page reads in the order a reader asks: *what was judged* (the subject, linked, with
its facts and levels), *the verdict* (each criterion's question, verdict, reason and suggested
change), *the evidence*, then beside them *the rubric* and *the independent review*. The
meta-standards that rate the record itself close the page on their own band, so a gold on the
record is never read as a gold on the subject.

## 6. Open items

1. One filter model for the grid and the explorer, with dates.
2. Saved, shareable grid views in the address, not only in local storage.
3. `display` for meta kinds (Scorecard, Rule, Kind, Field, Rubric, Assessment) in
   `packages/meta-scoring`.
4. A density setting for very large kinds (Doc, Field) on cards.

## Sources

- Seikika: [report-ux.md](./report-ux.md), [design-system.md](./design-system.md),
  [relational-exploration.md](./relational-exploration.md), `crates/seikika-model/schema/manifest.schema.json`
  (`$defs.kind.properties.display`), `npm/ui-kit/src/DataGrid.vue`, `npm/report-ui/src/lib/kind-display.ts`.
- TanStack Table v9 (`@tanstack/vue-table` 9.3.1): grouping, ordering, pinning and sorting features
  used by the grid; read in `node_modules`.
- Ark UI Menu (`@ark-ui/vue` 5.40.1): the column menu; read in `node_modules`.
- AG Grid, MUI X Data Grid, Backstage and Port: secondary, from their public documentation as
  previously read; not re-verified in this session.
