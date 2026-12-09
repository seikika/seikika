# Acme, on a laptop

One portal image and Postgres. The catalog is read from a GitHub API (`GITHUB_API_URL`) and the
directory is pushed to the SCIM connector. Nothing in this portal is loaded from fixtures.
The design is [local simulation](../../docs/design/local-simulation.md).

Check the manifest before starting it:

```
seikika validate examples/acme-live
```

| | |
|---|---|
| Workload | [deploy/score.yaml](deploy/score.yaml) |
| Chart | [deploy/chart](deploy/chart) |
| Compose, for the dependencies and for a full local stack | [deploy/compose.yaml](deploy/compose.yaml) |

The image listens on `0.0.0.0:$PORT`. `DATABASE_URL` is the portal database. OpenFGA uses
that same database. Both clients default to `sslmode=verify-full` for remote databases. The laptop Compose file selects plaintext on its private network. OpenFGA replaces
OpenFGA's tuple table with a view of `seikika.derived_tuples`. `GITHUB_TOKEN` is a bearer
token for the GitHub API.
`GITHUB_API_URL` is the API root the connectors call (`/orgs/acme/repos`, contents, and the
other reads). The SCIM connector listens on port 9100 inside the same container. In the laptop Compose profile, the image pushes a demo directory: `bob` in `group:platform`, `alice` and `dave` in
`group:payments`, and `carol` in no group. That push is
[deploy/scim_seed.sh](deploy/scim_seed.sh). It is not a fixture load.

`deploy/up.sh --portal` builds the image from the binaries in `target/debug` and starts the
whole stack, including a local Git server and a GitHub-shaped façade. That script is how this
repository runs the stack. A deploy uses the image, the Score file, or the chart, and points
them at a GitHub API and Postgres that are already running.

The laptop Compose profile publishes on loopback and accepts `X-Seikika-User` for its demo identities. Bob administers the demo portal through the platform group.

The Helm and Score workloads use token authentication. Provision `DATABASE_URL`, `GITHUB_TOKEN`, `SEIKIKA_PATS`, `SEIKIKA_CONNECTOR_TOKENS`, `SEIKIKA_CONNECTOR_TOKEN` and `SEIKIKA_SCIM_TOKEN` in the Kubernetes Secret selected by `existingSecret`. The `idp` entry in the connector token map must match the separate connector credential. For Score, provision the declared database and secret resources. Set the GitHub API endpoint for your installation and provision your own directory through authenticated SCIM behind TLS.

Entity pages are `/e/<id>`, for example `/e/component:payments-api?as=alice`.
