---
name: display-show
description: >-
  Prints how a kind's entities are shown - its display keys, or with --resolved the page they get, each key marked with the file that set it. Use before and after changing a kind's display keys (template, about, relations, questions, hide), to check what a page will show and where to edit it.
---

# seikika display show

1. Pass the kind and the portal. Without `--resolved`, the command prints the kind's display keys as written and the file they are in.
2. Add `--resolved` to print the page spec readers lay out: the template's sections and blocks, with the kind's keys applied. A line a display key set ends with `# file#pointer`; an unmarked line is the template's.
3. Edit the key in the file the mark names, run `seikika validate`, and print the page again.

```
seikika display show Crate --resolved --portal .seikika
```

A kind whose display names no `facts` features up to four fields its scorecards' rules read; `--resolved` prints them as `facts: [..]  # inferred`. Set `display.facts` to choose them instead.

`-o json` prints `page`, `setBy` (each changed pointer and its origin), `hidden` and `inferredFacts` (empty when `display.facts` names the facts). It exits 2 when the portal is invalid or has no such kind; the error lists the kinds.
