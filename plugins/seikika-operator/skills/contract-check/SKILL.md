---
name: contract-check
description: >-
  Checks a schema contract file and, with --against, that it is a compatible change from a git revision. Use before committing a change to a schema-contract.yaml or a migration it lists.
---

# seikika contract check

1. Run it on the contract file. Without `--against` it checks the file alone: ids count up from 1,
   levels never fall, every migration file exists, every relation lists `<column> <type>`.
2. Pass `--against` the merge base to check the change: applied migrations unchanged, and every
   removed or retyped table column raises `minWriter`, every removed or retyped view column raises
   `minReader` in the new migration.
   A contract is named by its `contract:` key, not its path: when the file is not at the same path
   at the revision, the check compares it with the one file there that declares the same name and
   says `moved from PATH`. Only a name the revision does not have is a new contract.
3. Exit 0 is compatible, 1 refuses with a `REFUSED` line per problem, 2 could not tell (an unknown
   revision, a file that does not load at the revision).

```
seikika contract check crates/seikika-store/schema-contract.yaml
seikika contract check crates/seikika-dx/contract/schema-contract.yaml --against "$(git merge-base origin/main HEAD)"
mise run check:schema-contracts "$(git merge-base origin/main HEAD)"
```

Never edit an applied migration to make the check pass: add a migration. When a view must lose a
column, add `…_v2_…` views beside the v1 ones rather than raising `minReader`, so readers move when
they are ready. The design is docs/design/schema-contracts.md.
