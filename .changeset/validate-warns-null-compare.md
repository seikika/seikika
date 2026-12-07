---
"seikika": patch
---

`seikika validate` warns (`cel.null-compare`) when a scorecard rule, `appliesTo` or computed field compares an `entity` field with `null` without testing it with `has()`. Reading an absent field is an error in CEL, so `entity.system != null` on an entity without `system` scores unknown rather than fail, and the rule's level can still be granted. The warning suggests `has(entity.system)` instead; scoring is unchanged.
