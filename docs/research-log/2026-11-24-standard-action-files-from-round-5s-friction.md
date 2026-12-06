---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# Standard action files, from round 5's friction

**Context:** `examples/federated-actions/minimal-repo`

The minimal repo now keeps its action, `federation` and `tests` in an included `actions/add-code-of-conduct.yaml`, and a new case checks a precondition over `entity.name` with `contact: '{portal}@acme.dev'`: 5/5 pass in a fresh git copy; with the precondition removed that case fails (`state is succeeded, not blocked`). `scripts/m5-acceptance.sh` first failed at step 9 (`portal minimal-repo declares no federation.runner`): the workspace connector read a child's `federation` from its own file only. Read from the merged manifest, the script passes, the key pinned in the included file. The `add-action` skill's four YAML blocks, written out as files over an empty bare origin, validated, passed 5/5, were served, requested (exit 3), approved by bob (`succeeded`), verified and landed `CODE_OF_CONDUCT.md` on `main`. `agentskills validate` passes on `add-action` and `test`
