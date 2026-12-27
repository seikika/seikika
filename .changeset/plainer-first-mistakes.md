---
"seikika": patch
---

Some mistakes are now said where and when you make them:

- `seikika serve --detach` says at once that a changed policy needs `SEIKIKA_REPLACES_POLICY`, not after 60 seconds.
- `seikika serve --stop` stops a portal whose manifest is not valid. It only reads the portal's name.
- A mistake in what `kindExtensions` adds to a kind names the file and place of the extension. Before, it could name the package that owns the kind.
