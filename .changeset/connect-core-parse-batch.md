---
"seikika": patch
---

`seikika_connect_core::check::parse_batch` parses an ingest body (a JSON array, or one JSON object per line) as `POST /v1/ingest` does; the route now calls it. Cargo-fuzz targets in `fuzz/` run it, manifest validation and CEL, and ClusterFuzzLite fuzzes them on pull requests that reach them.
