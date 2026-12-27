---
"seikika": patch
---

The git-files connector no longer deletes entities because of a slip in a file:

- With `backstage`, a misspelled or missing `kind`, a name that is not valid, and a `Location` pattern that cannot be followed keep what the file declared before. The read counts as incomplete until the file is repaired.
- Without `backstage`, a file that is not valid YAML keeps every record of its kinds. Before, its records were deleted and nothing was reported.
- A broken catalog file keeps the documents of its entities.
- With `backstage`, an entity that is declared twice and a kind that is misspelled from the start also make the read incomplete. They were only in the log. Both alert until the file is corrected.
- With `backstage` and `root`, the entities and documents of a checkout whose directory disappears stay, and the read counts as incomplete. An empty directory with its name removes them.
- With `splitKinds`, an entry without a `kind` or a name, or with a kind that looks like a misspelled one, or a file cut down to a single word, keeps every record of its kinds and makes the read incomplete.
- A page that cannot be read, and a documentation folder that the host lists only in part, keep all documents. In a GitHub repository with too many files, a documentation folder and the folder of a `Location` pattern are now listed by themselves, so their files are read.
