---
date: 2026-11-21
commit: 0b9b225c37
---

# Root causes

**Context:** D01M7ZZYZ1SXSTHDZQK8A1CZMMN

On this repository, a probe doc that fails `names-sdlc-layer` now reports the whole chain: `maintainer-repo` failing → `maintainer-docs` fell silver → none → the new doc → its evidence → the record. Before, the cause showed only as `· changed … new (none)`. A planted ruff finding reports its evidence and `reproduce: ruff check … scripts/take-it-out.py`. `crates/seikika-cli/tests/ratchet.rs` tests both, through `--verdict` (`detail`, nested `causes`). On its first run the feature diagnosed its own design doc: the docs rule's evidence text contained a bare "SDLC", so any doc quoting it failed the rule. The evidence now quotes it
