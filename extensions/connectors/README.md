# Build a Seikika backend connector

A connector is an executable. Seikika launches it, sends JSON commands on stdin and reads records on stdout. This part of the box carries source data into a portal. Package authors can use the Python, TypeScript/Node or Go SDK from this checkout, or implement the [v1 wire contract](v1.md) directly.

## Run your first connector

From the repository root, use a built Seikika CLI and Python 3.10 or later. The SDK runs from source and has no runtime dependencies.

```sh
export PATH="$PWD/target/debug:$PATH"
export PYTHONPATH="$PWD/extensions/connectors/python"
seikika connector test --name example --portal examples/connector-scaffold/portal -- \
  python3 extensions/connectors/examples/first.py
seikika connector drive --kinds example-item --config '{"seed":"alpha"}' -- \
  python3 extensions/connectors/examples/first.py
```

The test exercises registration, resync, scoped refresh, missing IDs, repeated reads and continued service after a cancel. The drive prints one record with external ID `example:alpha` and data `{"id":"alpha","title":"Example alpha"}`. Change the seed to read a different item.

The [first connector](examples/first.py) supplies two callbacks. Its scan yields external ID and JSON object pairs. Its lookup returns the object or a missing value. Register a map of kinds to readers. The SDK advertises resync for each kind and `external_ids` refresh for each reader with a lookup. Omitting lookup gives you a scan-only kind. On a failed upstream read, raise or return an error so Seikika can distinguish a service failure from an empty inventory.

## Choose a language

| Runtime | Local use | Worked Grafana reader |
| --- | --- | --- |
| Python 3.10+ | Import `serve`, `RecordKind` and `ConnectorError` from `seikika_connector`. Use `PYTHONPATH` as above or install `extensions/connectors/python` into your virtual environment. Return `None` for a lookup miss. | [Python example](python/grafana_dashboards.py) |
| Node 22+ with ESM | Import `serve` and `ConnectorError` from `node/index.mjs`, or install the local `node` directory into your project as `@seikika/connector`. TypeScript resolves the supplied declarations. Use an iterable or async iterable for scan and return `null` for a miss. The example runs directly on Node 22.18+ with TypeScript stripping enabled by default. | [TypeScript example](node/grafana-dashboards.mts) |
| Go 1.21+ | Build in the `go` module, or use a local module `replace` for `github.com/seikika/seikika/extensions/connectors/go` in a consumer. Provide `Source.Kinds`. Use the callback context on upstream requests, propagate errors from `emit`, and return `nil, nil` for a missing ID. | [Go example](go/cmd/grafana-dashboards/main.go) |
| Other languages | Write a UTF-8 JSON object and LF, flush, then read a command. A small Perl connector below uses the core JSON library. | [Raw stdio example](examples/raw/connector.pl) |

```sh
seikika connector test --name example --portal examples/connector-scaffold/portal -- \
  perl extensions/connectors/examples/raw/connector.pl
```

SDK helpers cover the pull operations issued by the current host. The full wire format also defines state, logs, explicit deletes, selector and cursor scopes, and other completion statuses. Those are available to raw implementations. The Rust SDK also provides the remote HTTP transport. [Wire reference](v1.md)

## Read a Grafana dashboard

All three examples read the configured dashboard UID through Grafana's HTTP API. They emit the same `dashboard` record with a stable `grafana:<uid>` external ID, UID and title. A 404 means the dashboard is absent. A 503 fails the read and leaves its snapshot open. The examples use anonymous local Grafana, a five-second HTTP timeout and disabled redirects.

The sample portal maps the record to `dashboard:<uid>`. For a local Grafana serving the `seikika-runtime` dashboard at port 3000, run from the repository root:

```sh
area=$PWD/extensions/connectors
config='{"url":"http://127.0.0.1:3000","uid":"seikika-runtime"}'
seikika connector drive --kinds dashboard --config "$config" -- python3 "$area/python/grafana_dashboards.py"
seikika connector drive --kinds dashboard --config "$config" -- node "$area/node/grafana-dashboards.mts"

bin=$(mktemp -d)
(cd "$area/go" && go build -o "$bin/seikika-connector-grafana-dashboards" ./cmd/grafana-dashboards)
seikika connector test --name grafana-dashboards --portal "$area/examples/grafana" \
  --config "$config" -- "$bin/seikika-connector-grafana-dashboards"
SEIKIKA_CONNECTORS_DIR="$bin" seikika serve "$area/examples/grafana" --listen 127.0.0.1:3100
```

In a second terminal, read the mapped entity and request a fresh upstream read:

```sh
curl -fsS -H 'x-seikika-user:reader' http://127.0.0.1:3100/v1/entities/dashboard:seikika-runtime
curl -fsS -X POST -H 'x-seikika-user:reader' http://127.0.0.1:3100/v1/entities/dashboard:seikika-runtime/refresh
```

Use the returned command ID with `GET /v1/commands/<id>?wait=10` to see the status, counts and snapshot. For an interpreted connector, place an executable launcher named `seikika-connector-grafana-dashboards` in the same directory. Have it `exec` the absolute interpreter and script paths. A supervised connector gets a restricted environment and its resolved config in `SEIKIKA_CONNECTOR_CONFIG`. Install Python dependencies in the launcher's virtual environment. The examples need only their adjacent SDK module.

## Run conformance and integration checks

From a checkout with its normal Seikika build prerequisites, build the CLI with `cargo build --locked -p seikika-cli`. The test entry point needs Python, Node 22.18+, Perl with JSON::PP and the Go toolchain on PATH.

```sh
python3 extensions/connectors/tests/check.py
extensions/connectors/tests/with-grafana.sh
```

The first command uses a loopback HTTP fixture and the real Rust CLI, offline report and supervisor. It runs the same command vectors and error cases for all three SDKs. It uses ephemeral ports, binaries and state directories. Pass `--seikika /path/to/seikika` to select a different build.

The second command also starts the pinned Grafana service-catalog container, mounts the project's dashboard and repeats the host checks against that service. It uses Docker and curl. PR #183 branched before the fixture landed on main. On that base the script reads the fixture from main commit `4e0c66f1636d98a64f5b133e81ed13c144d0ca9b`. In a shallow checkout, either fetch that commit or point `GRAFANA_FIXTURE_DIR` at its `examples/cloudflare-containers/observability` directory. To use an already running local fixture, pass `--grafana-url http://127.0.0.1:<port>` to the Python entry point.

CI wiring is one call to `check.py` after building the CLI with the three runtimes installed. A Docker-enabled integration job can call `with-grafana.sh` in its place. [Verification record](verification.md)
