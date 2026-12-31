# Metric catalog (SemVer)

Names, units and required labels are SemVer-covered. Adding optional labels is
minor; renaming or removing is major. Owned by `seikika-telemetry` (maintainer
SDLC).

Pin: OpenTelemetry Rust **0.33.x**. MCP gen-ai semantic conventions are
Development; pin the revision when enabling MCP span attrs beyond the catalog
counter.

## v1 required set

| Name | Type | Unit | Labels | Notes |
|---|---|---|---|---|
| `seikika_ingest_records_total` | counter | 1 | — | |
| `seikika_ingest_batches_total` | counter | 1 | — | |
| `seikika_recomputes_total` | counter | 1 | — | |
| `seikika_recompute_seconds` | gauge | s | — | Last duration; histogram migration next minor |
| `seikika_snapshot_lag_seconds` | gauge | s | — | How long an input has waited to be published; 0 when none waits (v1-spec §10.5) |
| `seikika_snapshot_age_seconds` | gauge | s | — | Time since the last publication, which grows while nothing changes. Exported while `TELEMETRY_PROM_ALIASES` ≠ `0` |
| `seikika_command_duration_seconds` | histogram | s | `status` | Not recorded yet |
| `seikika_run_transitions_total` | counter | 1 | `state` | States that action runs reached |
| `seikika_authz_checks_total` | counter | 1 | `decision` | `allow` \| `deny` |
| `seikika_mcp_tool_calls_total` | counter | 1 | `tool`,`outcome` | |
| `seikika_graphql_operations_total` | counter | 1 | `operation`,`outcome` | One per completed registered operation, including each batch member. [Outcomes and rollout checks](../../experiments/graphql/README.md#monitor-the-rollout) |
| `seikika_connector_lag_seconds` | gauge | s | `connector`,`kind` | Time since the connector last read every record of the kind |
| `seikika_connector_freshness_seconds` | gauge | s | `connector`,`kind` | How old records may get before they are read again; only for kinds with a `freshness` policy |
| `seikika_connector_failed_reads` | gauge | 1 | `connector`,`kind` | Reads that failed since the last successful one; 0 when the last one succeeded or was incomplete |
| `seikika_connector_incomplete_read` | gauge | 1 | `connector`,`kind` | 1 while the last read left something out, such as a file with an error; otherwise 0 |
| `seikika_connector_held_removals` | gauge | 1 | `connector`,`kind` | Records that the last complete read left out and that are kept, because 90% or more of the kind would go; otherwise 0 |
| `seikika_connector_never_read` | gauge | 1 | `connector`,`kind` | 1 until a first read of the kind has ended, well or badly; 0 for a remote connector without a `freshness` policy |
| `seikika_scoring_backlog` | gauge | 1 | — | Not recorded yet; always 0 |
| `seikika_action_runs_total` | counter | 1 | `action`,`state` | The same transitions by action |
| `seikika_index_freshness_seconds` | gauge | s | `index` | How long the index has been behind the published snapshot; `documents` is the only one |
| `seikika_http_request_seconds` | histogram | s | `method`,`route`,`status` | `route` is the matched pattern, never the path. `status` is 499 when the sender left before the answer |
| `seikika_postgres_connections` | gauge | 1 | `state` | `busy` \| `idle` \| `limit` |
| `seikika_publication_failures_total` | counter | 1 | — | Snapshots that could not be computed or stored |
| `seikika_audit_lost_total` | counter | 1 | — | Audit events that no database keeps, because it was out of reach for too long. They are in the log output |

`SEIKIKA_MCP_TRACE` NDJSON is **not** part of this catalog (contract coverage, F9).
