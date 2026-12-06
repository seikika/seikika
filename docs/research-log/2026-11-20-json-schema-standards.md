---
date: 2026-11-20
commit: e4c1e7ddd3
---

# JSON Schema standards

**Context:** D77

`workspace` emits one `json-schema` record per `crates/seikika-model/schema/*.json` (`$schema`, `$id`, title, description, remote `$ref`s, whether `schema.rs` or the reference validator names the file). `maintainer-schema`: manifest, connector-messages and executor-messages all gold. Open payload objects are not required to set `additionalProperties`. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 58/58. Workspace conformance 20/20 (json-schema resync: 3 records). Ratchet `--update` then `--ci` matches; no regressions. The compiler was not changed
