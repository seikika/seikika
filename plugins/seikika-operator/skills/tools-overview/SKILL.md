---
name: tools-overview
description: Inventory one or more plain Git checkouts, and summarize evidence from supplied check runs. Use when reviewing languages, package units and execution evidence before a change.
---

# seikika tools overview

1. Pass all Git checkout roots in one call. Request JSON for a machine-readable inventory.
2. Cite each revision. Compare language shares by detectable bytes and file counts separately. Use combined rows across repositories. Package rows name the owning manifest.
3. Pair each trusted `seikika-check-runs/v1` receipt with its checkout using `--evidence`. Relative paths resolve under that root. Repeat the flag for additional receipts.
4. Cite the receipt and run ID for each outcome. Never infer a pass from a manifest. With no receipt, report the outcome as unobserved.

```sh
seikika tools overview /repos/first /repos/second
seikika tools overview /repos/first /repos/second --format json
seikika tools overview /repos/first /repos/second \
  --evidence /repos/second /work/check-runs.json
```

The command reads working trees without a portal or network. Markdown
is the default. Totals include rows outside each sample. For file types
and policy coverage use `seikika tools coverage`. To compare committed
files with completed checks use `seikika tools coverage runs`.
