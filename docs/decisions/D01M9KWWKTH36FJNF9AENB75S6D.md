---
id: D01M9KWWKTH36FJNF9AENB75S6D
decided: 2026-12-12T01:11:43Z
---

# Keep checkout inventory and reporting tool-neutral

## Decision Outcome

Remove the deprecated `seikika tools find` command, its discovery catalog,
and the named configuration and npm script previews in checkout overview.
Overview v4 reports Git scope, languages, package or workspace units, and
optional run receipt summaries. Tool pin export takes an explicit installer
format with `tools config --for`.

## Confirmation

`seikika-check-runs/v1` accepts normalized per-file `outcomes` from any
producer. Qlty and MegaLinter native reports now need to be normalized before
ingestion. The reporting commands verify revision and subject scope and
preserve the producer's identity, version and bundle digest. Dedicated
producer scripts and connectors handle native formats where needed.

## Decision Drivers

The repository evidence benchmark supports prioritizing portable evidence
and reporting. Direct inspection yielded a median of 13/20 in the recovery
comparison and Seikika yielded 12/20. A manually curated discovery catalog
adds recurring maintenance and gives agents another source of unverified
configuration claims.

Use direct inspection as the report-quality floor in future comparisons.
Verify that receipts from different implementations can feed the same
standards and reporting workflow.

## More Information

[Benchmark results](../../experiments/repository-evidence-ab/ROUND-3-RESULTS.md) ·
[Receipt contract and migration](../../packages/capability-coverage/README.md) ·
[Prior deprecation](D01M9KDK9GQWFJD2ZPJMTZ349WS.md)
