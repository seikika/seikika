---
date: 2026-11-21
commit: 567ed124b6
---

# yamark 0.6.1 is not idempotent

Found while formatting `crates/seikika-cli/src/tool-catalog.yaml`. A flow sequence too wide for one line, inside a mapping in a list item (`- name: x` then `configs: [a, b, …]`), becomes a block sequence indented four spaces on the first `yamark format`, and two on the second, with the defaults and no `yamark.toml`. `--check` after one pass fails. Workaround: run `yamark format` until `--check` passes. Not yet reported upstream.
