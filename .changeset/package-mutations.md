---
"seikika": minor
---

See which rule changes your package tests catch

- `seikika test --mutations` now replays matching rules in the included package's own test portal. Its fixtures stay separate from yours.
- With `--format json`, compare the `portal` and `package` results for each edit. An `example` shows a fixture whose rule outcome changed without a failing assertion. Use it to decide which expectation to add.
