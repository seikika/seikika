---
"@seikika/ui": minor
---

Data grid group rows open from a larger disclosure button with a turning chevron and a row-count pill, and summarise each column they do not group by: average and sum for numbers, a coloured distribution with counts for few values, and distinct and empty counts for free text, with every value and count on hover or focus (`@seikika/ui/grid-aggregate`). The **Columns** settings open as a panel over the table from the right end of the toolbar, and close on Escape or a click outside. The filter builder lays its rows out in one line on wide containers. `kindRole` counts reserved kinds and kinds that declare `role: meta` as meta, and `CollectionView` gains a `notice` slot for a line, such as the active filter, shown in either layout. Tooltips mount only while open.
