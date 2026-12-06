---
date: 2026-11-23
commit: 44fe19b434
---

# Yamark 0.6.1 changes a flow mapping with an apostrophe

In `{type: string, description: The benchmark's name.}`, which is valid YAML and was accepted by `seikika validate`, the first `yamark format` turned the value into `{type: "string, description: The benchmark's name.}"}`, a different document. A block mapping with the same text formats correctly (into a flow mapping with the description quoted). Until it is fixed upstream, quote any text with an apostrophe in a flow mapping, or write it as a block, and rerun `seikika validate` after formatting
