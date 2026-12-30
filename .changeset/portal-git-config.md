---
"seikika": patch
---

The portal's own git — fetching publication sources, preparing change worktrees, committing, and syncing federated clones — now pins `core.hooksPath` and `core.fsmonitor` to fixed values, passed as command-line options that hold even over a repository's own `.git/config`. The rest of the operator's git configuration, such as credentials, proxies and URL rewrites, is unchanged.
