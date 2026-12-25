---
"seikika": minor
---

A portal can read Backstage catalog files with no Backstage running, groups and users included.

- The git-files connector's `backstage` setting sends the records the Backstage connector sends, so the Backstage package maps them and entity ids stay the same. It resolves short references, and follows path patterns and `Location` entities within a repository.
- Groups and users are read only from the repositories `backstage.orgFrom` names. A second repository cannot take over an entity another one declared.
- `splitKinds` logs the kinds it leaves out.
- `seikika connector records` names a rejected record, the field and the fix, and prints the connector's warnings. The server logs a connector's warnings and errors at their level.
- `seikika serve` says to create the database when it does not exist.
