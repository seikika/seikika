---
"seikika": minor
---

An operator can let a group read a restricted field, or the level or details of a scorecard, without making its members administrators. Name the group and the parts under `authz.readers` in the manifest. The members read those parts of the entities they may already view, and nothing else changes for them or for anyone else.
