---
"seikika": minor
---

Reuse complete, digest-pinned connector results across reports, tree publications and assessment queues with `--evidence-plan`. Load staged records and SARIF, or deliver validated snapshots through the Rust connector SDK. Live collection remains the default.

The runner now rejects incomplete SARIF runs, failed invocations and unchanged output files. Supply SARIF 2.1.0 with an explicit results array for each run and a file URI for each primary location. Tools with custom exit codes may need an adapter.
