---
"seikika": patch
---

`seikika assess brief` and `seikika assess refresh` no longer run connectors that supply nothing to the entity, such as a runner that tests every crate. `assess brief` takes several entities and briefs them from one run. With `-o json`, several entities print an array. When `--skip` leaves out a connector that supplies the entity's kind, the error names it instead of saying only that there is no such entity.
