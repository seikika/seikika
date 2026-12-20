# Build a Seikika backend connector

A connector is an executable. Seikika launches it, sends JSON commands on stdin and reads records on stdout. This part of the box carries source data into a portal. Package authors can use the Python, JavaScript/TypeScript or Go SDK from this checkout, or implement the [v1 wire contract](v1.md) directly.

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

Seed at least one record to exercise a positive scoped refresh. The current CLI also accepts a successful empty scan and checks an advertised external-ID lookup against a missing ID. The test exercises registration, resync, scoped refresh, missing IDs, repeated reads and continued service after a cancel. The drive prints one record with external ID `example:alpha` and data `{"id":"alpha","title":"Example alpha"}`. Change the seed to read a different item.

The [first connector](examples/first.py) supplies two callbacks. Its scan yields external ID and JSON object pairs. Its lookup returns the object or a missing value. Register a map of kinds to readers. The SDK advertises resync for each kind and `external_ids` refresh for each reader with a lookup. Omitting lookup gives you a scan-only kind. On a failed upstream read, raise or return an error so Seikika can distinguish a service failure from an empty inventory.

## Choose a language

| Runtime | Local use | Worked Grafana reader |
| --- | --- | --- |
| [Python 3.10+](python/README.md) | Import `serve`, `RecordKind` and `ConnectorError` from `seikika_connector`. Use `PYTHONPATH` as above or install `extensions/connectors/python` into your virtual environment. Return `None` for a lookup miss. | [Python example](python/grafana_dashboards.py) |
| [Node 22+ with ESM](node/README.md) | Import `serve` and `ConnectorError` from `node/index.mjs`, or install the local `node` directory into your project as `@seikika/connector`. TypeScript resolves the supplied declarations. Use an iterable or async iterable for scan and return `null` for a miss. The example runs directly on Node 22.18+ with TypeScript stripping enabled by default. | [TypeScript example](node/grafana-dashboards.mts) |
| Go 1.21+ | Build in the `go` module or follow the [Go consumer example](go/README.md) to use a local module `replace` for `github.com/seikika/seikika/extensions/connectors/go` in a consumer. Provide `Source.Kinds`. Use the callback context on upstream requests, propagate errors from `emit`, and return `nil, nil` for a missing ID. | [Go example](go/cmd/grafana-dashboards/main.go) |
| Other languages | Write a UTF-8 JSON object and LF, flush, then read a command. A small Perl connector below uses the core JSON library. | [Raw stdio example](examples/raw/connector.pl) |

```sh
seikika connector test --name example --portal examples/connector-scaffold/portal -- \
  perl extensions/connectors/examples/raw/connector.pl
```

SDK helpers cover the pull operations issued by the current host. The full wire format also defines state, logs, explicit deletes, selector and cursor scopes, and other completion statuses. Those are available to raw implementations. The Rust SDK also provides the remote HTTP transport. [Wire reference](v1.md)

## Install and ship a connector

Install the SDK into the application you distribute. Python imports `seikika_connector`
from the `seikika-connector` distribution. Node imports `@seikika/connector` by package
name. Each package README includes its installation commands, a runnable reader, its
public API, and its error handling. Use a published version from PyPI or npm once the
version you need appears there. For a source build, install the Python directory or pack
and install the Node tarball. Keep the SDK version pinned in your connector project.

For a new project, the installed SDK can generate a reader and a portal manifest:

```sh
# Python: run in the environment where you installed the distribution.
python -m seikika_connector init inventory
seikika connector test --name example --portal inventory -- python inventory/connector.py
```

```sh
# JavaScript: run inside the npm project with @seikika/connector installed.
npm exec -- seikika-connector-init inventory
seikika connector test --name example --portal inventory -- node inventory/connector.mjs
```

Choose one generator for a new directory. Both include the same seeded item, a scoped
lookup, and a mapping to the portal's `example-item` kind.

The host starts an executable named `seikika-connector-<name>` from
`SEIKIKA_CONNECTORS_DIR`. Point its launcher at your installed interpreter and reader.
The host resolves configuration into `SEIKIKA_CONNECTOR_CONFIG`. The Python
`read_config()` and Node `readConfig()` helpers parse that object. Validate source-specific
settings before starting the reader. Use stderr for diagnostics, and send only messages
that are safe to share with portal users in a `ConnectorError`.

A full scan authorizes removal of missing records when it completes. Fail the scan if
pagination stops on an upstream error. For a confirmed lookup miss, return `None` in
Python or `null` in Node. Set timeouts in your HTTP client and test with an upstream
timeout, a missing ID, and a seeded record before shipping your connector.

[Installed-package walkthrough](https://seikika.com/authors/connector-quickstart/) · [SDK API reference](https://seikika.com/reference/sdks/) · [Wire compatibility](v1.md) · [Host recovery and deployment checks](operations.md)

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

## Substitute the Python GitLab connector

The [Python GitLab reader](python/gitlab.py) implements the existing `gitlab` connector's group and project kinds. It reads the configured group and its descendants, direct active members, and non-archived projects including those in subgroups. Group members below `minAccess` appear in the access map. The membership list contains only users meeting the threshold. Scoped refresh retrieves current groups and projects by external ID.

Use the [existing org portal](../../examples/federated-actions/gitlab-org/seikika.yaml) and the same JSON config as the Rust connector. Its keys are `group`, `url` or `apiUrl`, `token`, and `minAccess`. The default minimum access is 30. The client reads up to 1,000 pages of 100 items per list and fails the scan if it cannot establish completeness. A missing list response or a full final page at the limit leaves the kind open for a retry. [Rust reference](../../crates/seikika-connector-gitlab/src/main.rs) · [GitLab groups API](https://docs.gitlab.com/api/groups/) · [Direct group members](https://docs.gitlab.com/api/members/)

```sh
cargo build --locked -p seikika-cli -p seikika-connector-gitlab
extensions/connectors/tests/with-gitlab.sh
```

The test provisions a disposable GitLab CE with the repository's [GitLab harness](../../scripts/gitlab/harness.sh). It seeds private groups, memberships and a project and compares every record field with Rust using a local read-only token. Add `--federation` to run the repository's federated actions acceptance script with the Python implementation installed as the GitLab connector. That mode also needs the federation and assessment connectors, the runner and the file tool (`cargo build --locked -p seikika-connector-federation -p seikika-connector-assessments -p seikika-connector-runner -p seikika-file-facts`), a GitLab Runner and the host resources described by the harness.

## Run conformance and integration checks

From a checkout with its normal Seikika build prerequisites, build the CLI with `cargo build --locked -p seikika-cli`. The test entry point needs Python, Node 22.18+, Perl with JSON::PP and the Go toolchain on PATH.

```sh
python3 extensions/connectors/tests/check.py
extensions/connectors/tests/with-grafana.sh
```

The first command uses a loopback HTTP fixture and the real Rust CLI, offline report and supervisor. It runs the same command vectors and error cases for all three SDKs. It uses ephemeral ports, binaries and state directories. Pass `--seikika /path/to/seikika` to select a different build. Add `--legacy-host` when testing a release such as 0.2.1 that starts connectors without the wire version selector.

The second command also starts the pinned Grafana service-catalog container, mounts the project's dashboard and repeats the host checks against that service. It uses Docker and curl. To use an already running local fixture, pass `--grafana-url http://127.0.0.1:<port>` to the Python entry point.

To check a new language SDK against the same [command vectors](tests/cases.json), implement the dashboard reader above as an executable and run it as a candidate. This path needs Python, the built Seikika CLI and the candidate's runtime. It checks wire frames, diagnostics, typed failures, the real CLI and the served entity. The two-kind failure fixtures in the full suite exercise each bundled SDK separately.

```sh
python3 extensions/connectors/tests/check.py --candidate /absolute/path/to/my-dashboard-reader
```

To qualify the Python and Node packages for a release, run `mise run test:connector-sdks`
from the repository root after installing the workspace dependencies and building the CLI.
It runs the language test suites, builds a wheel from the Python source distribution, packs
the npm tarball, and installs them in an isolated consumer. The checks exercise the generated
starters and the Grafana readers with the real host. The Node consumer also checks the shipped
declarations in strict TypeScript mode. [Installed-package checks](tests/installed.py)

For a service-backed integration run, use `with-grafana.sh`. Build the runner and file tool with `cargo build --locked -p seikika-connector-runner -p seikika-file-facts`. Run `python3 extensions/connectors/tests/native_scope.py` to check scoped refreshes across record kinds. [Verification record](verification.md)

For release qualification, run the [host recovery, database restart and confinement checks](operations.md).
