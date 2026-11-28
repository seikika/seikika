# Operating a supervised connector

Start with the same host binary, connector launcher, runtime and manifest that will run in the portal. For a source with many records, include its largest representative record in a test scan. The v1 host accepts up to 8,388,608 UTF-8 bytes before LF per frame. The host and SDK limits apply before any catalog mapping.

## Rehearse a customer inventory

Run the [inventory reader](examples/inventory/reader.py) against a synthetic, paginated upstream with Python 3.10+ on a POSIX host. From the repository root, point the rehearsal at a built CLI or the [v0.2.1 release](https://github.com/seikika/seikika/releases/tag/v0.2.1).

```sh
python3 extensions/connectors/tests/customer_pilot.py --seikika target/debug/seikika
```

A successful run prints JSON with the SDK and CLI checksums, conformance count, and catalog observations. Look for three preserved entities after the second page fails twice, then a new entity and a 404 for the removed one after the source recovers. The same run exercises a failed lookup, permission denial, upstream timeout, and rename by stable ID. Each run installs the checkout's Python SDK in a temporary operator directory and generates its own read-only fixture credential.

## Reuse an existing simulator

| What you need to exercise | Foundation to reuse |
| --- | --- |
| A stdio connector calling a synthetic HTTP API | Supply a request handler to `http_fixture` in [host.py](tests/host.py). It binds a loopback port for the lifetime of the scenario. The handler owns its data, routes, pagination and failure cases. |
| A connector supervised by Seikika | Use `serve(cli, portal, work, env)` from the same module. It waits for HTTP, captures the server log and stops the process on exit. Assert the catalog or command state your scenario needs after HTTP is available. The inventory, SDK, lifecycle and PostgreSQL checks use this path. |
| A provisioned Grafana dashboard | The [SDK runner](tests/with-grafana.sh) and [service-catalog acceptance](../../scripts/service-catalog-acceptance.sh) share the [Grafana fixture](../../scripts/fixtures/grafana.sh). It starts the observability example's pinned base image with a read-only dashboard. Service-catalog acceptance also requests a loopback Prometheus port and seeds metrics. |

For GitHub record parity, use the [reference portal mock](../../examples/reference-portal/tools/mock_github.py). For changes backed by actual Git objects, use the [Forgejo deployment](../../examples/acme-live/README.md). The [Forge benchmark](../../experiments/connector-ab/README.md) has its own tenant and pagination contracts and runs with isolated Python. GitLab acceptance uses the existing [GitLab container harness](../../scripts/gitlab/harness.sh).

## Qualify a build

Run the commands below from the checkout. The lifecycle check requires a POSIX host and Python. It spends about two minutes exercising the actual registration and refresh deadlines. The database test needs Docker, Python, Node and Go. It starts a pinned PostgreSQL 16 instance with a generated fixture password on an ephemeral loopback port and removes its container and volume on exit.

```sh
cargo build --workspace --locked
python3 extensions/connectors/tests/lifecycle.py
python3 extensions/connectors/tests/postgres.py
extensions/connectors/tests/with-grafana.sh
```

The lifecycle check ends a worker during registration, after command delivery and during refresh. It verifies the previous child has exited, observes the old command's status, and waits for a successful replacement read. It also checks that malformed, out-of-scope and incomplete output preserve prior data or exports. The database check serves and refreshes one dashboard using each SDK against the same database, then reopens it in a fresh server with connectors disabled. Two subsequent scans verify every ID and title across paginated reads of a single snapshot, including the removal of 70 dashboards from an inventory of 1,201.

On a Linux host configured for required confinement, run `python3 extensions/connectors/tests/lifecycle.py --require-landlock` in the intended container and kernel. This gate exits unsuccessfully if the host refuses to launch the connector. The regular lifecycle test checks refusal behavior on kernels without Landlock. The default supervisor setting is `best-effort`. For a deployment that requires confinement, set `SEIKIKA_CONNECTOR_CONFINEMENT=required` and require `/readyz` to report `connectors.refused == 0` and `connectors.unconfined == 0`. Readiness can return HTTP 200 while a connector is refused. The operator endpoint `/v1/connectors` identifies each instance and its confinement result.

## Diagnose a failed read

| Observation | What to check |
| --- | --- |
| No registration or repeated restarts | Inspect the connector name and session error in the server log. Confirm the launcher flushes a valid registration within 30 seconds, writes diagnostics to stderr and can find its runtime under the supervisor's environment allowlist. |
| A command reports `disconnected` or `timed_out` | Inspect the command with `GET /v1/commands/{id}`. Check the upstream request timeout and terminal reply. After registration recovers, retry the read using stable external IDs. |
| A resync reports `incomplete_snapshot` | Find the requested kind missing a marker. Return a failed or partial completion on an interrupted scan. Emit a marker for a successful empty scan. |
| The previous report is still on disk | Check the CLI exit status before consuming an artifact. Set `SEIKIKA_REPORT_CONNECTOR_TIMEOUT_SECS` to the job's intended limit and ensure the connector exits after stdin closes. |

The supervisor terminates the connector's direct process. A launcher should use `exec` to make the actual worker that process. A connector that starts subprocesses owns their lifecycle. Offline report, drive and test launch executables with the invoking environment. Run those checks with fixture credentials in an environment appropriate for the connector. [Supervisor implementation](../../crates/seikika-api/src/connectors.rs) · [Wire contract](v1.md)

To roll back a connector, restore the previous executable and matching config and restart its supervisor. Verify a scoped refresh and the source's last successful read in the portal. Records committed before a failure can remain visible until a successful resync reconciles that kind. Preserve the previous report and a database backup when recovery must restore historical records.
