---
"seikika": minor
---

Setting up a portal over existing Backstage catalog files takes one command, and edits arrive in seconds.

- `seikika init --from-catalog DIR --org-from REPO --admin EMAIL` writes the connector, the permission policy and the administrator. It lists the choices when you leave out who may define groups or who administers, and never picks for you.
- The git-files connector notices when a file it read from a local checkout changes, or a repository is added or removed. Local checkouts no longer need `freshness`.
- Connectors written with the Rust SDK can implement `Source::changed` to ask for a full read when their source changes.
