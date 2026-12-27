---
"seikika": minor
---

`seikika plan PATH --remote URL` shows what a changed manifest does to the records of a running portal. The portal computes the difference and returns only that. It needs an administrator, because the difference can name anything in the catalog. `POST /v1/plans` is the same for scripts. The Markdown output of `seikika plan` now lists the entities that are added and removed, and stops each list after 100 lines.
