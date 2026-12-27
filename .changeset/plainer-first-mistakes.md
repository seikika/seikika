---
"seikika": patch
---

Some mistakes are now said where and when you make them:

- `seikika serve --detach` says at once that a changed policy needs `SEIKIKA_REPLACES_POLICY`, not after 60 seconds.
- `seikika serve --stop` stops a portal whose manifest is not valid. It only reads the portal's name.
- A mistake in what `kindExtensions` adds to a kind names the file and place of the extension. Before, it could name the package that owns the kind.
- `seikika init --from-catalog` lists the catalog files in folders that the portal does not read. `--also-path` adds a path or a pattern.
- The git-files connector logs which repositories have none of the files in `paths`.
