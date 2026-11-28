# Batch 18 reproductions

## Ingest reconciliation

The API regression runs the normal ingest function with an in-memory store and the reference portal manifest. A completed repository resync sees one of ten existing IDs and retains all ten. A second resync sees two IDs and retains exactly those two. This verifies the inclusive 90% threshold and an allowed 80% deletion with no remote data source.

```sh
cargo test -p seikika-api --lib resync_holds_deletes_at_the_threshold_and_applies_smaller_changes
```

## Released artifacts

The v0.2.1 tag workflow succeeded for all five archive targets. Its reusable image job successfully built, pushed and attested the image. Its mise smoke job installed the published CLI and workspace connector. The record runs from 22:34:23 to 22:52:47 UTC, or 18 minutes and 24 seconds. The plan job took 17 seconds. These are observations of one release rather than a series of measurements. [Release run](https://github.com/seikika/seikika/actions/runs/45905645699)

The preceding batch separately verified that the published v0.2.1 Linux CLI reaches readiness and exports its Prometheus metrics on the reference portal. OTLP export and an additional portal still need evidence for that operator stage. [Published monitoring reproduction](../batch-17/reproductions.md)
