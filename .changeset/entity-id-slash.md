---
"seikika": patch
---

Clearer answers while you set up a portal over catalog files.

- `seikika init --from-catalog` lists the people it found, not only the groups, when you leave out `--admin`. It also says that a group makes every member an administrator.
- A portal's owner whose name has special characters no longer gives a manifest that cannot be read.
- A request such as `/v1/entities/component:default/web` still answers 404, and now says to write the slash as `%2F`.
