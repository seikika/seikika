---
"seikika": patch
---

The git-files connector no longer deletes entities because of a slip in a file:

- With `backstage`, a misspelled or missing `kind`, a name that is not valid, and a `Location` pattern that cannot be followed keep what the file declared before. The read counts as incomplete until the file is repaired.
- Without `backstage`, a file that is not valid YAML keeps every record of its kinds. Before, its records were deleted and nothing was reported.
- A broken catalog file keeps the documents of its entities.
