---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# `seikika test` on the working tree, and the `add-action` skill

**Context:** `plugins/seikika-operator/skills/add-action`

The minimal repo's four action cases passed in a repository with no commit yet and an untracked file; afterwards it still had no commit and `git status` was unchanged (unit test `the_scratch_base_is_the_working_tree_even_before_the_first_commit`). The skill's two manifests, extracted from its fenced blocks into two fresh repositories and an org portal listing them by path: `validate` 0 errors; `serve --detach` printed the key, pinned with one `sed`; `seikika run --as ann` listed both children's actions; a request on `portal:beta` exited 3, bob's `--approve --wait` exited 0 `succeeded` (verified by the child portal), and beta's main had `CODE_OF_CONDUCT.md` with the `Seikika-Run`, `Requested-By` and `Approved-By` trailers. `agentskills validate` passed for `add-action`, `test` and `run`; the skill ratchet scored `add-action` silver; M5 acceptance passed
