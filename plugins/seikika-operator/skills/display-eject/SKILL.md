---
name: display-eject
description: >-
  Prints a kind's resolved entity page as a Vue single-file component with one native slot per section, the starting point for a version 2 page extension that arranges the page in code. Use when page spec keys (sections, layout, after, collapsed) cannot express the arrangement a kind needs; prefer YAML while they can.
---

# seikika display eject

1. First try the page spec: `seikika display show KIND --resolved` prints the page the kind gets, and `display.page` can add, move, collapse and lay out sections. Eject only for what YAML cannot say, such as two columns of different sections or components between them.
2. Run `seikika display eject KIND --portal DIR > KindPage.vue`. The component renders `<component :is="'slot'" name="SECTION" />` for each section of the resolved page, in order, with the section's question as a comment.
3. Move slots, wrap them in your own elements and add your own components between them, but keep every slot: to leave a section out, add it to the kind's `display.hide`. Each section is still drawn by the host from YAML, so later page spec edits to a section's blocks show up without ejecting again.
4. Register it in a reviewed extension module as `{ apiVersion: 2, id: "acme/kind-page", target: "page", kind: "KIND", mount }`, where `mount` mounts the component into the element it is given (see `vueComponent` in `examples/catalog-ui-extensions/src/adapters.mjs`). Build the report with `SEIKIKA_UI_EXTENSIONS` pointing at the module.
5. Check the page: the host needs exactly one slot per section of the kind's page. When it finds a missing, extra or duplicate slot, it logs a warning and shows the standard page. After adding a section to the page spec, eject again or add its slot.

```
seikika display eject Crate --portal .seikika > CratePage.vue
```

A kind takes a page extension or a version 1 layout, not both: both are dropped when they meet. It exits 2 when the portal is invalid or the kind is unknown.
