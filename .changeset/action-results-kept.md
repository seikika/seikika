---
"seikika": patch
---

A portal with PostgreSQL loses fewer results of actions:

- When the database connection breaks while an action runs, such as during a restart of the database, the portal stores the result once the database answers, for up to ten minutes. Before, the run was marked as interrupted although the action had finished.
- An action whose output contains a NUL character no longer stays in the state `running`.
- Many approvals or runs at the same time wait for each other for up to 5 seconds. Before, some of them got HTTP 503 at once.
- An instance starts while a backup reads the database. Before, the start failed until the backup was done.
