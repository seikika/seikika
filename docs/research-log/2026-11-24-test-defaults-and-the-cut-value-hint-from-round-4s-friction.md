---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# Test `defaults` and the cut-value hint, from round 4's friction

**Context:** `examples/federated-actions/minimal-repo`

The minimal repo's test file, rewritten with `defaults:` so each case states only what it varies, passed 4/4 in a fresh git copy. Adding `reason: Replaced by x, which is better.` to the default `inputs` (unquoted, inside `{…}`) failed the three cases that inherit it, each with `"which is better." looks like the rest of a value cut at a comma: quote values that contain commas inside {…}` beside `reason is not an input`. A unit test covers merge, replacement, `null` removal and a misspelt key in `defaults`. `agentskills validate` passes on the `test` and `add-action` skills
