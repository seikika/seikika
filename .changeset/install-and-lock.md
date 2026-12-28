---
"seikika": patch
---

`seikika install` and the files it uses:

- A `seikika.lock` that cannot be read, such as one with merge conflict markers, is an error. Before, it counted as empty: `install` replaced every pin, and other commands checked none.
- `install --frozen` fails when a connector that the lock pins cannot be fetched. Before, this was a warning.
- An interrupted `install` no longer leaves an empty directory that later runs take for the package.
- The commands that `init` and `serve --detach` print work for a path with a space.
- `init --from-catalog --name true` writes a valid portal.
- `connector test` and `report` no longer print the value of a field that has the wrong type.
- `serve --help` no longer prints the value of `SEIKIKA_STORE_COMMAND`.
