---
title: Score a coverage run twice
description: Combine two simulated Rust coverage jobs and check that both reports retain the same failure.
tool: Rust coverage
---

Run this from the Seikika source checkout with Node.js 24, Bash, jq and a matching
`seikika` on your path. If you build locally, run `cargo build --locked` and
`export PATH="$PWD/target/debug:$PATH"` first. Check that `seikika report --help`
lists `--evidence-plan`.

The example simulates a CI coordinator. It knows which two crates to expect before it
collects the results. It saves a receipt for each one, writes a plan listing their
hashes and prints the hash of the plan. A receipt describes a completed measurement.
One crate still falls short of the required coverage.

## Publish once and read twice

Run this block in a fresh shell. The files stay in a private temporary directory.
The two built-in inventory and assessment readers are outside this example's scope.

```bash
sample=examples/evidence-replay
dir=$(mktemp -d)/inputs
pin=$(node "$sample/publish.mjs" "$dir")
export SEIKIKA_EVIDENCE_SHA256="$pin"
export SEIKIKA_EVIDENCE_PLAN="$dir/plan.json"
export SEIKIKA_EVIDENCE_TRACE=1
skip=seikika,seikika-assessments
seikika report "$sample/portal" --skip "$skip" -o json > "$dir/report.json"
seikika report "$sample/portal" --skip "$skip" --tree > "$dir/tree.json"
jq '{evidence, scores}' "$dir/report.json" "$dir/tree.json"
```

Look for two `reused` events with two records each. Both reports show the same
`planSha256`. The `covered` rule passes for `crate:api` at 100% and fails for
`crate:worker` at 75%. The tree report can now travel to a parent portal. The
standalone JSON and tree formats can include different manifest metadata.

## Lose one job

In the same shell, set aside the worker's receipt and repeat the report.

```bash
mv "$dir/worker.json" "$dir/held.json"
seikika report "$sample/portal" --skip "$skip" -o json
```

The command exits with an error naming `worker.json` and emits no report. Restore
the file with `mv "$dir/held.json" "$dir/worker.json"` and repeat the report.
If the ten-minute validity window has passed, repeat the first block in a fresh
directory. Close the shell to clear the variables and discard the temporary files.

This example uses simulated counts and a trusted local publisher. For production,
bind the plan to your checkout or source window and obtain the plan hash through
an authenticated channel. Use the producer's original observation times.
