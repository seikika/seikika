---
"seikika": minor
---

A portal that runs connectors can run on several instances that share one Postgres database.

- One instance runs the connectors. Another takes over about 10 seconds after a crash, or in under a second when the first is stopped. An action that was in progress is not run twice.
- On SIGTERM an instance refuses new actions with HTTP 503 and finishes those it is running, for up to `SEIKIKA_SHUTDOWN_GRACE_SECONDS` (8 by default).
- `GET /v1/connectors` shows which instance runs the connectors in `control`.
- Stop the old instance before the first upgrade to this release. Later upgrades can replace instances one at a time.
- A connector whose first read fails is read again after 10 seconds, with waits that double up to 10 minutes. `GET /v1/connectors` lists failed reads with their error.
- A request to preview, run, approve or cancel an action no longer fails with HTTP 503 when the catalog is published while the server prepares it. The server prepares it again on the new catalog.
- An approval that arrives before a connector registers again, for example after a restart, answers HTTP 503 with `connector-unavailable`. Before, it could fail the run as `preview_stale`.
- A run that needs no approval answers the same while its connector is not registered. Before, it was recorded and failed at once. Preview it again when the connector is back: the first preview could not list its effects.
- A run in a child portal's clone no longer fails when the parent portal reads the same clone at that moment.
