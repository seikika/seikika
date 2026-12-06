---
"shell": minor
"local-code-review": minor
"infrastructure": minor
---

The `shell`, `local-code-review` and `infrastructure` packages run their own adapters, so nothing is copied into your checkout. Set `files` for shell, `revision` for local-code-review, and `inventory`, `receipts` and `maxAge` for infrastructure. Shell's `command` and local-code-review's `evidenceCommand` are deprecated and keep working until the next major version; infrastructure's `command` is for a producer you own, and one that names `collect.py` runs the pinned adapter with its arguments.
