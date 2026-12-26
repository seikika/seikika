---
"seikika": patch
---

A shared portal restarts under another spelling of its path, or on another machine, without `SEIKIKA_REPLACES_POLICY`.

- The policy digest leaves out the paths that Seikika adds itself, so the same files always give the same digest. A database that still holds the earlier digest of the same policy continues without a setting.
- When `seikika serve --detach` times out, it prints the server's warnings in place of its own requests, and `--stop` then finds the server.
