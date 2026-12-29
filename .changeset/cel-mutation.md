---
"seikika": minor
---

Run `seikika test --mutations` to see which scorecard edits your portal assertions catch. Add `--format json` for rule IDs, replacements and witnesses.

Rust callers can use `seikika_expr::mutation::generate` to test Boolean CEL predicates with deterministic inversions, condition deletions and integer boundary edits.
