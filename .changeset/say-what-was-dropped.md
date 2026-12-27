---
"seikika": minor
---

Seikika says so when something you configured has no effect:

- A mapping that sets a field whose `sources` do not list the connector reports `map.unlisted-source`. Records of one connector that give one entity different values report `map.same-id`. Both appear in `seikika test`, on the operator page and in the server's log.
- `seikika validate` warns about settings that nothing reads yet: `ui.bundles`, `writeBack`, `mcp.promote` and `x-seikika-widget` (`setting.no-effect`).
- `seikika test` says when a portal lists no tests, and fails when the files it lists hold none. It runs a `command` action only in a case that says `runCommand: true`. Tests of `change` actions now work in a shallow clone, as CI makes.
- `seikika refresh` and the `refresh_entity` tool fail when a connector could not read the entity, and print its reason.

The portal shows **Refresh** only for an entity that a connector can read again, and an entity's page says when the last read of its source failed or left something out. Every refusal under `/v1` is a problem document. A request that Seikika cannot check permissions for is answered with 503, also for administrators.

A surface's relative `package` starts at the file that declares it. A mail or webhook channel starts with the portal and no longer misses what is sent in its first seconds. A failed connection to the mail server names its cause.
