---
"seikika": patch
---

`seikika describe portal --results` no longer says that a new waiver covers a passing rule when the committed results were recorded before the waiver. Its `outcome` is `unrecorded`, so meta-waiver's `still-needed` passes until the results are updated and then judges the waiver on them.
