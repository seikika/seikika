---
"seikika": patch
---

The git-files connector no longer deletes entities because of a slip in a file:

- With `backstage`, a misspelled or missing `kind`, a name that is not valid, and a `Location` pattern that cannot be followed keep what the file declared before. The read counts as incomplete until the file is repaired.
- Without `backstage`, a file that is not valid YAML keeps every record of its kinds. Before, its records were deleted and nothing was reported.
- A broken catalog file keeps the documents of its entities.
- With `backstage`, an entity that is declared twice and a kind that is misspelled from the start also make the read incomplete. They were only in the log. Both alert until the file is corrected.
- With `backstage` and `root`, the entities and documents of a checkout whose directory disappears stay, and the read counts as incomplete. An empty directory with its name removes them.
