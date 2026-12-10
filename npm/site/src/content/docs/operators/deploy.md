---
title: Deploy and operate a portal
description: Start a portal with Postgres and OpenFGA, check readiness, and verify the rollout.
sidebar:
  order: 5
---

A shared portal needs a validated configuration, a persistent Postgres database, identities for callers, and the connector binaries and credentials the manifest requires. Use the [local tutorial](/start/portal/) to try the product with fixtures before configuring a shared deployment.

To apply your organization's branding, [add a logo and brand color](/operators/branding/) before validating and deploying the manifest.

## Prepare the deployment

1. Choose a [release or source revision](/start/versions/) and pin it. For a container, start from the release image, such as `ghcr.io/seikika/seikika:0.10.0`, and add your portal directory at `/portal`. Without a container, put the matching CLI and required connectors on the host, and install OpenFGA. [Image Dockerfile for v0.10.0](https://github.com/seikika/seikika/blob/v0.10.0/image/Dockerfile)
2. Provision Postgres. Use a database for this portal and store its connection URL as a secret. Configure transport security for the database. If OpenFGA needs a different connection URL, set `SEIKIKA_OPENFGA_DATASTORE_URI`.
3. Configure [authentication and authorization](/operators/access/) and [connector secrets](/operators/secrets/). Keep the service behind HTTPS and limit access to internal endpoints such as `/metrics`. Set `SEIKIKA_CONNECTOR_CONFINEMENT=required` on a host with Landlock if the deployment depends on connector confinement.
4. Run `seikika validate PATH_TO_PORTAL`, `seikika test PATH_TO_PORTAL`, and `seikika doctor PATH_TO_PORTAL`. Replace `PATH_TO_PORTAL` with the directory that holds the manifest.

If your deployment cannot pull from GHCR, build the container locally from the public release archives. Set `tag=v0.10.0` in the build instructions for this release. [Build a release image locally](https://github.com/seikika/seikika/blob/v0.10.0/docs/RELEASING.md#build-a-release-image-locally)

## Upgrade a shared portal to 0.10.0

Before switching traffic, rehearse the upgrade with the same database trust settings, secret providers and caller roles as the shared service. Install the updated portal and CLI to pick up the JSON parser fix. [Release notes](https://github.com/seikika/seikika/releases/tag/v0.10.0) · [Upgrade and rollback procedure](/start/versions/#verify-an-upgrade)

| What you use | What to check in staging |
|---|---|
| Remote Postgres | `seikika serve` defaults to `sslmode=verify-full` for a remote database. Review any explicit `sslmode` in `DATABASE_URL` and `PGSSLMODE` in the service environment. Use a hostname on the database certificate and make its issuing CA certificate available to the service. Apply the same check to `SEIKIKA_OPENFGA_DATASTORE_URI` if you set it. If startup reports a certificate error, check the hostname and trust chain. |
| Remote signing keys, Vault or webhooks | Use HTTPS for `SEIKIKA_JWKS_URL` when fetching remote signing keys, for a remote Vault address and for remote webhook actions that send a token. Configure the final secret-provider URL directly because the secrets client refuses redirects. Sign in with the configured issuer and verify that a connector using the secret can read a known record. |
| SCIM provisioning | Set a separate provisioning token on the connector and at the identity provider before restarting. Provision a test user followed by a group and verify membership in the portal. [SCIM settings and checks](/connectors/scim/reference/#set-up-provisioning) |
| Acme Helm or Score workload | Provision the Secret named by the chart's `existingSecret`, or the database and secret resources declared by Score. Include the portal access tokens, GitHub token, connector ingest credential and SCIM provisioning token. The `idp` entry in `SEIKIKA_CONNECTOR_TOKENS` must match `SEIKIKA_CONNECTOR_TOKEN`. [Acme deployment settings](https://github.com/seikika/seikika/tree/v0.10.0/examples/acme-live#readme) |

For a private database CA, add its public certificate to the release image's Debian trust store before starting the service. In a derived Dockerfile, copy one PEM certificate per `.crt` file to `/usr/local/share/ca-certificates/`, run `update-ca-certificates` as root, then restore `USER 65532:65532`. [Release Dockerfile](https://github.com/seikika/seikika/blob/v0.10.0/image/Dockerfile) · [Debian CA certificate format](https://manpages.debian.org/bookworm/ca-certificates/update-ca-certificates.8.en.html)

If you consume run records, read `GET /v1/runs/{id}` for an existing staging run as an ordinary viewer of its entity. Expect only `id`, `action`, `entity`, `state` and `started`. The requester, an administrator or a reader with detail access to the entity can see the full record. On `GET /v1/snapshot`, only administrators receive diagnostics and catalog-wide counts. Update clients that expect those fields on every response. [HTTP API](/users/api/)

Review `command` and `change` actions before rollout. Their programs have 60 seconds for preview, 600 seconds for a run and 1 MiB per output stream. Move longer work to an asynchronous executor and keep output within the limit. If you serve without Postgres on Unix, run the service as the owner of its run directory. Seikika sets `served/<portal>/runs` under the state directory to owner-only permissions when reopening it. [Action runtime limits](https://github.com/seikika/seikika/blob/v0.10.0/docs/design/action-runs.md#served-run-visibility-and-local-command-limits)

If you install packages from an OCI registry, check that each package layer fits the 64 MiB download limit. After a failed pull, correct the package and retry the install. [Registry response limits](/concepts/package-distribution/)

## Start the service

Set `DATABASE_URL`, the settings for your [authentication mode](/operators/access/), and the connector settings in your service environment. On a host without a container, set the shell variable `PATH_TO_PORTAL` to the absolute path to the portal directory. The following command uses token authentication and binds loopback for a reverse proxy on the same machine.

```bash
SEIKIKA_AUTH_MODE=token seikika serve "$PATH_TO_PORTAL" \
  --listen 127.0.0.1:8080 --database-url "$DATABASE_URL"
```

A container host can set `PORT` to bind on all interfaces inside the container. An explicit `--listen` wins over `PORT`. Route traffic through your host's access controls before exposing the port.

For a full local simulation with Postgres, a Git service, and connector inputs, follow [the Acme example](https://github.com/seikika/seikika/tree/main/examples/acme-live). Its credentials and development identity settings are for a practice environment.

For Cloudflare, deploy a Worker and one Container with a direct PostgreSQL connection. The example includes authorization for a parent portal and the configuration for passing secrets into the container. [Cloudflare Containers example](https://github.com/seikika/seikika/tree/main/examples/cloudflare-containers)

## Verify the rollout

```bash
curl -fsS http://127.0.0.1:8080/healthz
curl -fsS http://127.0.0.1:8080/readyz
```

`/healthz` shows that the process answers. `/readyz` returns `"ready":true` and a snapshot after the first catalog is available. Check its connector confinement counts. Verify that an authenticated user can read a known entity, that a caller without access receives a redacted result or denial, and that a connector has supplied recent data. See [the HTTP API reference](/users/api/) for requests you can adapt.

Monitor readiness, connector logs, and catalog freshness. Back up Postgres and retain the manifest revision and image digest. Follow [Releases and upgrades](/start/versions/#verify-an-upgrade) to rehearse rollback.

If readiness fails or catalog data is missing, start with [portal troubleshooting](/start/troubleshooting/#running-a-portal). For a parent portal, also check [child access and runners](/operators/federate-actions/#configure-a-shared-parent). If your readers need a saved snapshot, see [static report hosting](/operators/publish/).

## Plan instances and restarts

Run a portal that runs connectors as one instance. Seikika keeps connector commands, sync cursors and the connector processes it supervises in the memory of one instance, and instances do not share them. Set your platform's minimum and maximum instance count to 1, and keep CPU allocated between requests (on Cloud Run, instance-based billing) so syncs and action checks keep running.

Actions are safe on several instances that share one database. Postgres records each run before it starts and lets one instance at a time change it, so a confirmation token starts one run and two approvals cannot both complete it.

A restart affects work in progress as follows.

| Work | After a restart |
|---|---|
| Queued or running connector commands | Forgotten. Each connector runs a full sync when it registers again. Request any refresh that was in progress again |
| An action waiting for approval | Kept. Approvers can still approve or reject it |
| An action that continues after its executor returns, such as a CI workflow or a connector run that reports a record to track | Kept. The portal checks its status again until it finishes |
| Any other action in flight, such as a `command` executor or a connector run still waiting for its answer | Failed with its effect unknown. Seikika does not run it again |

Before you run a failed action again, check its target entity to see whether the effect happened. Long or multi-step work belongs in an executor that can resume on its own, such as a CI workflow.
