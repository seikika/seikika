# Batch 17 reproductions

## Published operator artifact

The GitHub release lists the Linux x86-64 CLI archive for v0.2.1, published on 2026-11-26. Its SHA-256 matched the published checksum and the extracted binary reported `seikika 0.2.1`. The binary served the reference portal with fixture input and connectors disabled, listening on loopback. Its readiness check succeeded. The metrics response included a type for `seikika_snapshot_lag_seconds` and a sample for `seikika_ingest_records_total`. The session archive retains release metadata, the checksum result, server logs and the endpoint responses. This verifies the released Prometheus surface. OTLP export and a second portal were outside this probe. [Release](https://github.com/seikika/seikika/releases/tag/v0.2.1)

## Zizmor output and scorecard inputs

The pinned zizmor 1.32.0 scanned an inert checkout workflow in offline mode. Its SARIF contained a Medium `artipacked` finding and a High `unpinned-uses` finding. A documented exception in the scratch fixture removed the Medium result from default SARIF, with no suppressed-result record. Running with `--no-ignores` restored it. The gold rule uses the remaining findings after excluding `unpinned-uses`, and the medium rule uses the Medium count. The session archive retains the fixtures, tool version and full SARIF. This reproduces the score input mechanism without reusing the original scratch workflow. [Scorecard declarations](../../../../../packages/github-actions/fragments/github-actions.yaml)
