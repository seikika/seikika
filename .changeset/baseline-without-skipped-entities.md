---
"seikika": minor
---

The ratchet baseline no longer stores entities a scorecard skips and says nothing else about (`{"level": "skipped"}`), so two branches that each add an exempt or out-of-scope file no longer conflict in it. A baseline that still holds such rows is not stale, and `seikika report --update` drops them. An entity that stops being skipped is now new to the baseline, so the scorecard's `newEntitiesAtLeast` floor applies to it.
