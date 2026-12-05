---
name: display-preview
description: >-
  Renders one entity's page from the portal's own data, with every display expression evaluated - as Markdown (what MCP entity_view returns), as the view model (json) or as the offline report opened on that page (html). Use after changing a kind's display keys or tier 2 page, to review what a reader and an agent will see and to diff it.
---

# seikika display preview

1. Run `seikika validate` first: it type-checks each display expression against the kind's fields.
2. Pass the kind, the portal and `--entity ID` (the kind's first entity when left out). Add `--fixtures` to read recorded connector data instead of running the connectors, or `--skip a,b` to leave connectors out.
3. Read the Markdown: one heading per section question, in page order. A block whose `when` is false is absent. A block whose expression failed shows `> block: error`; fix the expression in the file `seikika display show KIND --resolved` names, then preview again.
4. For layout, write `-o html` to a file and open it: the offline report, on that entity's page.

```
seikika display preview Crate --entity crate:seikika-derive --portal .seikika --fixtures
```

`-o json` prints the view model; `blocks` holds each evaluated block under `section/index`. It exits 2 when the portal is invalid, the kind is unknown, or the entity is missing or of another kind.
