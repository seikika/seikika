---
"seikika": patch
---

The HTTP connector no longer takes a part of a list for the whole, which would remove the other records:

- A page whose items `items` all leaves out is not the last page.
- A full read fails when the answer has a `Link` to a next page and the kind sets no `next`.
