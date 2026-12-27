---
"seikika": minor
---

A portal can read Backstage catalog files with no Backstage running, groups and users included.

- The git-files connector's `backstage` setting sends the records the Backstage connector sends, so the Backstage package maps them and entity ids stay the same. It resolves short references, and follows path patterns and `Location` entities within a repository.
- Groups and users are read only from the repositories `backstage.orgFrom` names. A second repository cannot take over an entity another one declared.
- A catalog file with an error keeps the entities it declared before, and every other file goes on updating. A key written twice is such an error, because a missing `---` between two entities reads that way. The log and `failed_reads` in `GET /v1/connectors` name the file. An error in a file that had groups or users, or that names other files, keeps all groups and users as they were. With Postgres, all of this holds after a restart too: the portal keeps what the files last declared and which repository each entity is from.
- `splitKinds` logs the kinds it leaves out.
- `seikika connector records` names a rejected record, the field and the fix, and prints the connector's warnings. The server logs a connector's warnings and errors at their level.
- `seikika serve` says to create the database when it does not exist.
