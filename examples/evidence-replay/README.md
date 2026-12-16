# Reuse Rust coverage across reports

Run the [worked example](story.md) from the checkout root with Node.js 24 and a
matching Seikika CLI on your path. The [evidence admission design](../../docs/design/evidence-admission.md)
explains how to replace the simulated records with real jobs, stage the files safely
and publish the same measurement to several consumers.

For a quick check in Bash, load both simulated jobs into the example portal.

```bash
(
  set -e
  dir=$(mktemp -d)/inputs
  pin=$(node examples/evidence-replay/publish.mjs "$dir")
  export SEIKIKA_EVIDENCE_SHA256="$pin"
  seikika report examples/evidence-replay/portal --evidence-plan "$dir/plan.json" \
    --skip seikika,seikika-assessments -o json
)
```

The API crate passes and the worker fails. Run `mise run test:evidence-replay` to
check that the tree publication agrees and a missing worker receipt stops the report.
