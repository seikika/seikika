---
"seikika": minor
---

Check catalog files before a merge

- `seikika catalog check` fails a change to Backstage catalog files that would remove an entity, keep one from changing, or give one to somebody by mistake. It names the file and the reason. In a pull request on GitHub or a merge request on GitLab it needs no options, and `actions/catalog-check` runs it in one step.
- To remove an entity on purpose, a commit message names it: `Catalog-Removes: component:default/pay`.
- With `--url` and `--token` it asks a running portal whether another repository has the entity already and whether the owner exists.
- An entry in a catalog file without a `kind` makes the read incomplete, as a misspelled one does.
