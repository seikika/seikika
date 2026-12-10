# seikika-action-playground

This private crate hosts the production Rust action lifecycle for the docs playground. It supplies an in-memory clock, reviewer, executor and observed workloads. The server and this host use the same run journal, approval rules, CEL evaluator and verification logic from [seikika-exec](../seikika-exec/src/machine.rs).

Build the WebAssembly module and run the fast scenarios from the repository root.

```sh
node npm/site/scripts/action-playground.mjs
```

The [replay guide](../../examples/action-playground/README.md) covers the real browser and HTTP comparison. The [action run design](../../docs/design/action-runs.md) describes the production lifecycle.
