---
id: D01M8TKEN9QQQ2K44P9369Z47GJ
decided: 2026-12-02T05:40:00Z
---

# The catalog entity browser uses TanStack Table

## Decision Outcome

The entity browser in the federation explorer renders through TanStack Table
and TanStack Virtual. Row grouping, column order, visibility, pinning, sizing,
header bands, and sorting stay in that MIT table. Seikika draws the table,
buttons, and links and virtualizes the scrollport. The catalog is not edited
from this grid.

## Decision Drivers

AG Grid's row grouping is not in the MIT edition. RevoGrid's row grouping is
a paid module. PrimeVue and Tabulator include the interactions, and they also
own the markup or a second visual system. A canvas grid would drop the real
table elements this explorer already uses.

## More Information

[Relational exploration](../design/relational-exploration.md)
