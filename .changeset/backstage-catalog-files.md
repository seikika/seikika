---
"seikika": minor
---

A portal can read Backstage catalog files with no Backstage running, groups and users included.

- The git-files connector's `backstage` setting sends the records the Backstage connector sends, so the Backstage package maps them and entity ids stay the same. It resolves short references, and follows path patterns and `Location` entities within a repository.
- Groups and users are read only from the repositories `backstage.orgFrom` names. While the connector retains its state, a competing declaration cannot displace the original repository.
- When a catalog file breaks, the connector keeps its last good records if available. Other known entries continue to update. A key written twice is such an error, because a missing `---` between two entities reads that way. The log and `failed_reads` in `GET /v1/connectors` name the file. An error in a file that had groups or users, or that names other files, keeps all groups and users as they were. With Postgres, an ordinary restart preserves that state.
- **Before upgrading or changing connector settings, repair broken catalog files and resolve duplicate declarations.** These changes and restarts without Postgres can clear the saved history. The portal defers new entries that might conflict with an unreadable file in another repository. When two repositories still claim an entity and no prior holder is known, it chooses neither. Check owners and access before reopening the portal.
- `splitKinds` logs the kinds it leaves out.
- `seikika connector records` names a rejected record, the field and the fix, and prints the connector's warnings. The server logs a connector's warnings and errors at their level.
- `seikika serve` says to create the database when it does not exist.
