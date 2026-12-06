---
"seikika": patch
---

A stale ratchet baseline now lists what `--update` would change, one line per entity (`+` added, `-` gone, `~` changed, at most 20), so a failing `report --ci` names what to look at without a second run.
