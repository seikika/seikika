---
date: 2026-12-19
---

# Route optional operator guidance by task

The [operator pilot](../../experiments/skill-routing/README.md) found no
miss on either assignment with the CLI and docs alone.

For the shipped revision, skills-ref 0.1.1 accepted the operator skill.
Both manifests passed JSON Schema validation against the vendored Agent
Plugins 1.0.0 schemas. A fresh Codex installation with the skills CLI
included one entry, both references and the evaluation cases.

Following the router's review guide, I challenged the production contact
score in a disposable copy of the submitted portal. The original reported
bronze for api, none for web and skipped for lab. A nonempty check gave
web bronze for TBD. The fixture suite rejected that check. The
[replay](../../experiments/skill-routing/replay.py) reproduces the comparison.
This exercise checks the review procedure on one task. It cannot establish
comparative benefit or native activation.
